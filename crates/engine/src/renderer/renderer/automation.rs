//! Playing automation lanes: values are read at the start of each segment,
//! and segments are kept short while a lane is active.

use studio_core::{AutomationScale, Bpm, EFFECT_SWITCH_ON, PlayMode, RenderAutomationTarget};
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
            | RenderAutomationTarget::MixerSend { .. }
            | RenderAutomationTarget::EffectMix { .. }
            | RenderAutomationTarget::EffectEnabled { .. }
    )
}

/// A target's last driven value and the static value to restore.
pub(super) struct AppliedAutomation {
    target: RenderAutomationTarget,
    value: f64,
    baseline: Option<f64>,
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
            let default = match &lane.scale {
                AutomationScale::Param(descriptor) => Some(descriptor.default),
                AutomationScale::Linear { .. } => None,
            };
            if self.remember(target, value, default) {
                gains |= self.drive(target, value, offset);
            }
        }
        if gains {
            self.voices.refresh_gains(&self.song.channels);
            self.refresh_instrument_gains(false);
        }
    }

    /// Records `value` as applied to `target`. False when nothing changed.
    pub(super) fn remember(
        &mut self,
        target: RenderAutomationTarget,
        value: f64,
        default: Option<f64>,
    ) -> bool {
        if let Some(entry) = self
            .automated
            .iter_mut()
            .find(|entry| entry.target == target)
        {
            if entry.value == value {
                return false;
            }
            entry.value = value;
        } else if self.automated.len() < self.automated.capacity() {
            use RenderAutomationTarget::*;
            let channel = |index| self.song.channels.get(index as usize);
            let track = |index| self.mixer.settings(index as usize);
            let effect = |index, at: u8| *track(index)?.effects.get(usize::from(at))?;
            let baseline = match target {
                ChannelVolume(index) => channel(index).map(|channel| f64::from(channel.volume)),
                ChannelPan(index) => channel(index).map(|channel| f64::from(channel.pan)),
                ChannelPitch(index) => channel(index).map(|channel| f64::from(channel.pitch)),
                MixerVolume(index) => track(index).map(|strip| f64::from(strip.volume)),
                MixerPan(index) => track(index).map(|strip| f64::from(strip.pan)),
                MixerSend { track: index, to } => track(index).and_then(|strip| {
                    let send = strip.sends.iter().flatten().find(|send| send.to == to)?;
                    Some(f64::from(send.level))
                }),
                EffectMix {
                    track: index,
                    index: at,
                } => effect(index, at).map(|effect| f64::from(effect.mix)),
                EffectEnabled {
                    track: index,
                    index: at,
                } => effect(index, at).map(|effect| if effect.enabled { 1.0 } else { 0.0 }),
                Processor { .. } => default,
                Tempo => Some(self.transport.tempo().0),
            };
            self.automated.push(AppliedAutomation {
                target,
                value,
                baseline,
            });
        } else {
            return false;
        }
        true
    }

    /// A live edit becomes the static value while its lane is active.
    pub(super) fn edit_automated(&mut self, target: RenderAutomationTarget, value: f64) -> bool {
        let playing = self.automating();
        let Some(entry) = self
            .automated
            .iter_mut()
            .find(|entry| entry.target == target)
        else {
            return false;
        };
        entry.baseline = Some(value);
        if !playing {
            entry.value = value;
        }
        playing
    }

    /// Applies one value. Returns true when channel gains need refreshing.
    pub(super) fn drive(
        &mut self,
        target: RenderAutomationTarget,
        value: f64,
        offset: usize,
    ) -> bool {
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
            RenderAutomationTarget::MixerSend { track, to } => {
                self.mixer.edit(usize::from(track), |strip| {
                    let send = strip.sends.iter_mut().flatten().find(|send| send.to == to);
                    if let Some(send) = send {
                        send.level = value as f32;
                    }
                });
            }
            RenderAutomationTarget::EffectMix { track, index } => {
                self.mixer
                    .edit_effect(usize::from(track), usize::from(index), |effect| {
                        effect.mix = (value as f32).clamp(0.0, 1.0);
                    });
            }
            RenderAutomationTarget::EffectEnabled { track, index } => {
                self.mixer
                    .edit_effect(usize::from(track), usize::from(index), |effect| {
                        effect.enabled = value >= EFFECT_SWITCH_ON;
                    });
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

    /// Restore settings for lanes that no longer drive the current position.
    pub(super) fn reset_automation(&mut self, keep_playing_lanes: bool) {
        let mut gains = false;
        let mut index = 0;
        while index < self.automated.len() {
            let target = self.automated[index].target;
            if keep_playing_lanes
                && self.song.automation.iter().any(|lane| {
                    lane.target == target && lane.value_at(self.transport.position()).is_some()
                })
            {
                index += 1;
                continue;
            }
            if let Some(value) = self.automated.swap_remove(index).baseline {
                gains |= self.drive(target, value, 0);
            }
        }
        if gains {
            self.voices.refresh_gains(&self.song.channels);
            self.refresh_instrument_gains(false);
        }
    }

    /// Channel, mixer and tempo state come from the new snapshot. Installed
    /// processors can outlive it, so retain their last value and baseline.
    pub(super) fn keep_processor_automation(&mut self) {
        self.automated
            .retain(|entry| matches!(entry.target, RenderAutomationTarget::Processor { .. }));
    }

    /// A new processor in `slot` starts from its saved values, so its lanes
    /// must be sent again.
    pub(super) fn forget_slot(&mut self, slot: u32) {
        self.automated.retain(|entry| {
            !matches!(entry.target, RenderAutomationTarget::Processor { slot: at, .. } if at == slot)
        });
    }
}
