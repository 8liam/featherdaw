//! Playing automation lanes: values are read at the start of each segment,
//! and segments are kept short while a lane is active.

use studio_core::{Bpm, PlayMode, RenderAutomationTarget};
use studio_plugin::EventKind;

use super::Renderer;
use crate::config::{AUTOMATION_INTERVAL_FRAMES, FRAME_EPSILON};

fn affects_gain(target: RenderAutomationTarget) -> bool {
    matches!(
        target,
        RenderAutomationTarget::ChannelVolume(_)
            | RenderAutomationTarget::ChannelPan(_)
            | RenderAutomationTarget::MixerVolume(_)
            | RenderAutomationTarget::MixerPan(_)
    )
}

impl Renderer {
    /// Whether automation drives anything right now. Lanes play in song mode only.
    pub(super) fn automating(&self) -> bool {
        self.transport.playing
            && self.transport.mode == PlayMode::Song
            && !self.song.automation.is_empty()
    }

    pub(super) fn split_gain_automation(&self) -> bool {
        // Recording can start playback partway through this block.
        (self.transport.playing || self.recording.is_some())
            && self.transport.mode == PlayMode::Song
            && self
                .song
                .automation
                .iter()
                .any(|lane| affects_gain(lane.target))
    }

    /// Keep the control rate for curves and also land on every gain breakpoint.
    pub(super) fn automation_interval(&self) -> usize {
        let mut frames = AUTOMATION_INTERVAL_FRAMES;
        for lane in self
            .song
            .automation
            .iter()
            .filter(|lane| affects_gain(lane.target))
        {
            let next = lane
                .spans
                .partition_point(|span| self.transport.due(span.start.0));
            let mut consider = |tick| {
                let until = self.transport.frames_until(tick);
                if until > 0 {
                    frames = frames.min(until as usize);
                }
            };
            if let Some(span) = lane.spans.get(next) {
                consider(span.start.0);
            }
            if let Some(span) = next.checked_sub(1).and_then(|at| lane.spans.get(at))
                && !self.transport.due(span.end.0)
            {
                let origin = span.start.0;
                let offset = span.offset.0;
                let tick_of = |point: &studio_core::AutomationPoint| {
                    origin.saturating_add(point.time.0.saturating_sub(offset))
                };
                let next = span
                    .points
                    .partition_point(|point| self.transport.due(tick_of(point)));
                if let Some(point) = span.points.get(next) {
                    consider(tick_of(point).min(span.end.0));
                } else {
                    consider(span.end.0);
                }
            }
        }
        frames
    }

    /// Moves every automated target to its value at the playhead. A changed
    /// processor value is queued at `offset` inside the block.
    pub(super) fn automate(&mut self, offset: usize) {
        let position = self.transport.position();
        let mut gains = false;
        for index in 0..self.song.automation.len() {
            let lane = &self.song.automation[index];
            let target = lane.target;
            let tick = if affects_gain(target) {
                position + FRAME_EPSILON / self.transport.frames_per_tick()
            } else {
                position
            };
            let Some(value) = lane.value_at(tick) else {
                continue;
            };
            if self.remember(target, value) {
                gains |= self.drive(target, value, offset);
            }
        }
        if gains {
            self.voices.refresh_gains(&self.song.channels);
            self.refresh_instrument_gains(false);
        }
    }

    /// Records `value` as applied to `target`. False when nothing changed.
    fn remember(&mut self, target: RenderAutomationTarget, value: f64) -> bool {
        if let Some(entry) = self.automated.iter_mut().find(|(at, _)| *at == target) {
            if entry.1 == value {
                return false;
            }
            entry.1 = value;
        } else if self.automated.len() < self.automated.capacity() {
            self.automated.push((target, value));
        }
        true
    }

    /// Applies one value. Returns true when channel gains need refreshing.
    fn drive(&mut self, target: RenderAutomationTarget, value: f64, offset: usize) -> bool {
        match target {
            RenderAutomationTarget::ChannelVolume(index) => {
                if let Some(channel) = self.song.channels.get_mut(index as usize) {
                    channel.volume = value as f32;
                    return true;
                }
            }
            RenderAutomationTarget::ChannelPan(index) => {
                if let Some(channel) = self.song.channels.get_mut(index as usize) {
                    channel.pan = value as f32;
                    return true;
                }
            }
            RenderAutomationTarget::ChannelPitch(index) => {
                if let Some(channel) = self.song.channels.get_mut(index as usize) {
                    channel.pitch = value as f32;
                }
            }
            RenderAutomationTarget::MixerVolume(track) => {
                self.mixer
                    .edit(usize::from(track), |strip| strip.volume = value as f32);
            }
            RenderAutomationTarget::MixerPan(track) => {
                self.mixer
                    .edit(usize::from(track), |strip| strip.pan = value as f32);
            }
            RenderAutomationTarget::Processor { slot, param } => {
                self.processors
                    .queue(slot, offset, EventKind::Param { id: param, value });
            }
            RenderAutomationTarget::Tempo => {
                if let Some(ratio) = self.transport.set_tempo(Bpm(value)) {
                    self.voices.stretch(ratio);
                    self.processors.stretch(ratio);
                }
            }
        }
        false
    }

    /// A new snapshot holds the static settings. While automation plays, put
    /// back what it last set for targets that are still automated; otherwise
    /// forget, so the next start applies every lane afresh.
    pub(super) fn restore_automation(&mut self) {
        if !self.automating() {
            self.automated.clear();
            return;
        }
        let song = &self.song;
        self.automated
            .retain(|(target, _)| song.automation.iter().any(|lane| lane.target == *target));
        let mut gains = false;
        for index in 0..self.automated.len() {
            let (target, value) = self.automated[index];
            gains |= self.drive(target, value, 0);
        }
        if gains {
            self.voices.refresh_gains(&self.song.channels);
            self.refresh_instrument_gains(false);
        }
    }

    /// A new processor in `slot` starts from its saved values, so its lanes
    /// must be sent again.
    pub(super) fn forget_slot(&mut self, slot: u32) {
        self.automated.retain(|(target, _)| {
            !matches!(target, RenderAutomationTarget::Processor { slot: at, .. } if *at == slot)
        });
    }
}
