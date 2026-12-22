//! Applying `EngineCommand`s on the audio thread.

use studio_core::{
    ChannelParam, EngineCommand, Garbage, Glide, LaunchQuantize, LaunchTarget, MixerParam,
    PlayMode, RenderAutomationTarget, RenderSong, Tick,
};

use std::sync::Arc;

use super::Renderer;
use crate::config::{COMMAND_QUEUE_CAPACITY, TRUE_THRESHOLD};
use crate::voice::rules::{NotePlay, Players};
use crate::voice::sampler::VoiceOrigin;
use studio_plugin::config::PITCH_BEND_RANGE_SEMITONES;
use studio_plugin::{EventKind, ExpressionKind};

impl Renderer {
    pub(super) fn drain_commands(&mut self) {
        // Bounded, so a fast producer cannot keep the callback here.
        for _ in 0..COMMAND_QUEUE_CAPACITY {
            let Ok(next) = self.commands.peek() else {
                return;
            };
            // These replace something that has to be handed back. Leave them
            // queued until there is somewhere to put it.
            let creates_garbage = matches!(
                next,
                EngineCommand::SwapSong(_)
                    | EngineCommand::Preview(_)
                    | EngineCommand::InstallProcessor { .. }
                    | EngineCommand::RemoveProcessor { .. }
                    | EngineCommand::SetMonitorInput(_)
                    | EngineCommand::SetPrintCapture(_)
            );
            if creates_garbage && !self.trash.has_room() {
                return;
            }
            if let Ok(command) = self.commands.pop() {
                self.apply(command);
            }
        }
    }

    fn apply(&mut self, command: EngineCommand) {
        match command {
            EngineCommand::Play => {
                if !self.transport.playing {
                    self.transport.playing = true;
                    self.reset_automation(self.automating());
                    if self.automating() {
                        self.automate(0);
                    }
                    self.reschedule();
                }
            }
            EngineCommand::StartRecording {
                count_in_bars,
                loop_song,
            } => self.start_recording(count_in_bars, loop_song),
            EngineCommand::EndRecording => self.end_recording(),
            EngineCommand::Pause => self.halt(),
            EngineCommand::Stop => {
                self.halt();
                self.transport.seek(0.0);
                self.reset_automation(false);
            }
            EngineCommand::SetPosition(tick) if self.recording.is_none() => self.jump(tick),
            EngineCommand::SetPosition(_) => {}
            EngineCommand::SetPlayMode(mode) => self.set_mode(mode),
            EngineCommand::SetCurrentPattern(pattern) => self.set_pattern(pattern),
            EngineCommand::SetTempo(tempo) => {
                if self.edit_automated(RenderAutomationTarget::Tempo, tempo.0) {
                    return;
                }
                if let Some(ratio) = self.transport.set_tempo(tempo) {
                    self.voices.stretch(ratio);
                    self.processors.stretch(ratio);
                    self.rules.arps.stretch(ratio);
                }
            }
            EngineCommand::SetMetronome(on) => {
                self.metronome.enabled = on;
                if !on {
                    self.metronome.silence();
                }
            }
            EngineCommand::SwapSong(song) => self.swap_song(song),
            EngineCommand::SetChannelParam {
                channel,
                param,
                value,
            } => self.set_channel(channel, param, value),
            EngineCommand::SetMixerParam {
                track,
                param,
                value,
            } => {
                let target = match param {
                    MixerParam::Volume => Some(RenderAutomationTarget::MixerVolume(track)),
                    MixerParam::Pan => Some(RenderAutomationTarget::MixerPan(track)),
                    _ => None,
                };
                if target.is_some_and(|target| self.edit_automated(target, f64::from(value))) {
                    return;
                }
                self.mixer.edit(usize::from(track), |strip| match param {
                    MixerParam::Volume => strip.volume = value,
                    MixerParam::Pan => strip.pan = value,
                    MixerParam::Mute => strip.muted = value > TRUE_THRESHOLD,
                    MixerParam::Solo => strip.solo = value > TRUE_THRESHOLD,
                });
            }
            EngineCommand::SetMixerSendLevel { track, to, level } => {
                let target = RenderAutomationTarget::MixerSend { track, to };
                if self.edit_automated(target, f64::from(level)) {
                    return;
                }
                self.mixer.edit(usize::from(track), |strip| {
                    let send = strip.sends.iter_mut().flatten().find(|send| send.to == to);
                    if let Some(send) = send {
                        send.level = level;
                    }
                });
            }
            EngineCommand::Launch { target, quantize } => self.launch(target, quantize),
            EngineCommand::ReleaseLaunch { target } => {
                let (scheduler, transport, mut stage) = self.stage(0);
                scheduler.launcher.release(target, transport, &mut stage);
            }
            EngineCommand::StopLaunches { track, quantize } => {
                self.scheduler
                    .launcher
                    .stop(track, quantize, &self.transport, &self.song);
            }
            EngineCommand::NoteOn {
                channel,
                key,
                velocity,
            } => self.note_on(channel, key, velocity),
            EngineCommand::NoteOff { channel, key } => self.note_off(channel, key),
            EngineCommand::PitchBend { channel, value } => self.pitch_bend(channel, value),
            EngineCommand::NoteExpression {
                channel,
                key,
                kind,
                value,
            } => self.note_expression(channel, key, kind, value),
            EngineCommand::Preview(request) => self.preview.start(request, &mut self.trash),
            EngineCommand::StopPreview => self.preview.stop(),
            EngineCommand::Panic => {
                self.voices.release_where(|_| true);
                for channel in 0..self.song.channels.len() as u32 {
                    self.pitch_bend(channel, 0.0);
                }
                self.processors.panic();
                self.rules.reset();
                self.preview.stop();
                self.metronome.silence();
            }
            EngineCommand::InstallProcessor { slot, processor } => {
                self.processors.install(slot, processor, &mut self.trash);
                self.forget_slot(slot);
            }
            EngineCommand::RemoveProcessor { slot } => {
                self.processors.remove(slot, &mut self.trash);
                self.forget_slot(slot);
            }
            EngineCommand::SetProcessorParam { slot, param, value } => {
                let target = RenderAutomationTarget::Processor { slot, param };
                if !self.edit_automated(target, value) {
                    self.processors.set_param(slot, param, value);
                }
            }
            EngineCommand::SetMonitorInput(input) => self.set_monitor_input(input),
            EngineCommand::SetMonitorRoutes(routes) => self.set_monitor_routes(routes),
            EngineCommand::SetPrintCapture(capture) => self.set_print_capture(capture),
        }
    }

    /// Presses a slot or scene, starting a stopped transport. During a
    /// count-in the launch waits for playback to begin.
    fn launch(&mut self, target: LaunchTarget, quantize: Option<LaunchQuantize>) {
        if !self.song.performance.enabled {
            return;
        }
        let launched =
            self.scheduler
                .launcher
                .launch(target, quantize, &self.transport, &self.song);
        if launched && !self.transport.playing && self.recording.is_none() {
            self.apply(EngineCommand::Play);
        }
    }

    fn pitch_bend(&mut self, channel: u32, value: f32) {
        let value = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if let Some(slot) = self.instrument_of(channel) {
            self.processors
                .queue(slot, 0, EventKind::PitchBend { channel: 0, value });
        } else if let Some(bend) = self.bends.get_mut(channel as usize) {
            *bend = value * PITCH_BEND_RANGE_SEMITONES as f32;
        }
    }

    fn instrument_of(&self, channel: u32) -> Option<u32> {
        self.song.channels.get(channel as usize)?.instrument
    }

    /// Points instrument gains at their channels' settings.
    pub(super) fn refresh_instrument_gains(&mut self, snap: bool) {
        for channel in &self.song.channels {
            if let Some(slot) = channel.instrument {
                self.processors.set_gains(slot, channel, snap);
            }
        }
    }

    /// Stops the transport and releases what it was playing. Live notes end
    /// too, as in FL: a key whose note off was lost must not keep sounding,
    /// or keep an instrument's own sequencer looping, while stopped.
    fn halt(&mut self) {
        self.end_recording();
        self.transport.playing = false;
        self.release_scheduled();
        self.release_live();
        self.metronome.silence();
    }

    fn release_live(&mut self) {
        self.voices
            .release_where(|voice| voice.origin == VoiceOrigin::Live);
        self.processors.release_live();
    }

    /// Ends launched clips and everything else the transport started.
    fn release_scheduled(&mut self) {
        self.scheduler.launcher.end_all(&self.transport, &self.song);
        self.voices
            .release_where(|voice| voice.origin != VoiceOrigin::Live);
        self.processors.release_held();
        self.rules.reset();
    }

    /// Whether song playback has reached the end of the time selection.
    pub(super) fn loop_due(&self) -> bool {
        let transport = &self.transport;
        transport.playing
            && transport.mode == PlayMode::Song
            && self.recording.as_ref().is_none_or(|take| take.loops)
            && self
                .song
                .loop_region
                .is_some_and(|region| transport.due(region.end.0))
    }

    /// Jumps back to the start of the time selection.
    pub(super) fn loop_back(&mut self) {
        if let Some(region) = self.song.loop_region {
            // A looping recording counts the passes, so its elapsed time
            // keeps growing across the jump.
            let wrapped = self
                .transport
                .wrapped_ticks
                .saturating_add(self.transport.tick().0.saturating_sub(region.start.0));
            self.jump(region.start);
            if self.recording.is_some() {
                self.transport.wrapped_ticks = wrapped;
            }
        }
    }

    /// Acts on a time marker playback reached: a skip jumps to the next
    /// marker, a pause stops with the playhead on the marker.
    pub(super) fn at_marker(&mut self, action: studio_core::RenderMarkerAction) {
        match action {
            studio_core::RenderMarkerAction::Skip { to } => self.jump(to),
            studio_core::RenderMarkerAction::Pause => {
                let at = self.transport.position();
                self.halt();
                self.transport.seek(at);
            }
        }
    }

    fn jump(&mut self, tick: Tick) {
        self.release_scheduled();
        self.transport.seek(tick.0 as f64);
        let song_mode = self.plays_arrangement();
        self.reset_automation(song_mode);
        if song_mode {
            self.automate(0);
        }
        self.reschedule();
    }

    /// Pattern and song positions are unrelated, so a switch starts over.
    fn set_mode(&mut self, mode: PlayMode) {
        if self.transport.mode != mode {
            self.transport.mode = mode;
            // Launched clips play on: the mode shows once performance ends.
            if !self.song.performance.enabled {
                self.jump(Tick::ZERO);
            }
        }
    }

    fn set_pattern(&mut self, pattern: u32) {
        if self.transport.pattern == pattern {
            return;
        }
        self.transport.pattern = pattern;
        if self.transport.mode == PlayMode::Pattern && !self.song.performance.enabled {
            self.release_scheduled();
            self.reschedule();
        }
    }

    pub(super) fn reschedule(&mut self) {
        let (scheduler, transport, mut stage) = self.stage(0);
        scheduler.seek(transport, &mut stage);
    }

    fn swap_song(&mut self, song: Box<RenderSong>) {
        // With nothing sounding there is nothing to ramp from.
        let idle = !self.transport.playing;
        self.keep_processor_automation();
        if song.performance.enabled != self.song.performance.enabled {
            self.release_scheduled();
        }
        let old = std::mem::replace(&mut self.song, song);
        self.release_rerouted(&old);
        self.trash.discard(Garbage::Song(old));
        // Channel indices and arpeggiator settings may have changed.
        self.rules.reset();
        if let Some(ratio) = self.transport.set_tempo(self.song.tempo) {
            self.voices.stretch(ratio);
            self.processors.stretch(ratio);
            self.rules.arps.stretch(ratio);
        }
        self.mixer.load(&self.song.mixer, &self.song.channels, idle);
        self.voices.refresh_gains(&self.song.channels);
        self.refresh_instrument_gains(idle);
        self.release_removed_clips();
        self.reset_automation(self.automating());
        if self.automating() {
            self.automate(0);
        }
        self.reschedule();
    }

    /// A live note off names a channel index, so it reaches whatever plays
    /// that index now. Live notes a swap leaves out of reach of the index
    /// they started on (a deleted or moved channel, a changed instrument or
    /// layer) end here, or their note off would never arrive.
    fn release_rerouted(&mut self, old: &RenderSong) {
        for slot in 0..self.processors.slot_count() {
            if !self.processors.has_live(slot) {
                continue;
            }
            let reachable = (0..old.channels.len() as u32)
                .any(|index| plays_slot(old, index, slot) && plays_slot(&self.song, index, slot));
            if !reachable {
                self.processors.release_live_slot(slot, 0);
            }
        }
        let song = &self.song;
        self.voices.release_where(|voice| {
            voice.origin == VoiceOrigin::Live
                && !song
                    .channels
                    .get(voice.channel as usize)
                    .and_then(|channel| channel.sample.as_ref())
                    .is_some_and(|sample| Arc::ptr_eq(sample, &voice.buffer))
        });
    }

    /// Notes play out after a swap, but a deleted or moved audio clip must not.
    fn release_removed_clips(&mut self) {
        let song = &self.song;
        self.voices.release_where(|voice| {
            // The launcher looks after its own.
            if voice.owner.is_some() {
                return false;
            }
            let VoiceOrigin::Clip {
                start,
                offset_frames,
                audio,
            } = voice.origin
            else {
                return false;
            };
            let same = |kind: studio_core::RenderClipKind| match kind {
                studio_core::RenderClipKind::Audio {
                    channel,
                    offset_frames: offset,
                    audio: other,
                } => {
                    channel == voice.channel && offset == offset_frames && other.identity() == audio
                }
                studio_core::RenderClipKind::Pattern { .. } => false,
            };
            let first = song.clips.partition_point(|clip| clip.start.0 < start);
            !song.clips[first..]
                .iter()
                .take_while(|clip| clip.start.0 == start)
                .any(|clip| same(clip.kind))
        });
    }

    fn set_channel(&mut self, channel: u32, param: ChannelParam, value: f32) {
        let automated = match param {
            ChannelParam::Volume => Some(RenderAutomationTarget::ChannelVolume(channel)),
            ChannelParam::Pan => Some(RenderAutomationTarget::ChannelPan(channel)),
            ChannelParam::Mute => None,
        };
        if automated.is_some_and(|target| self.edit_automated(target, f64::from(value))) {
            return;
        }
        let Some(target) = self.song.channels.get_mut(channel as usize) else {
            return;
        };
        match param {
            ChannelParam::Volume => target.volume = value,
            ChannelParam::Pan => target.pan = value,
            ChannelParam::Mute => target.muted = value > TRUE_THRESHOLD,
        }
        self.voices.refresh_gains(&self.song.channels);
        self.refresh_instrument_gains(false);
    }

    /// Starts a live note on a channel, or on each child of a layer.
    fn note_on(&mut self, index: u32, key: u8, velocity: f32) {
        let Some(channel) = self.song.channels.get(index as usize) else {
            return;
        };
        let song = &self.song;
        let mut players = Players {
            song,
            voices: &mut self.voices,
            processors: &mut self.processors,
            trash: &mut self.trash,
            rules: &mut self.rules,
            sample_rate: self.sample_rate,
        };
        let note = |channel| NotePlay {
            channel,
            key,
            velocity,
            release: 0.0,
            pan: 0.0,
            length: None,
            offset: 0,
            glide: Glide::Off,
            owner: None,
            fine_pitch: 0.0,
            curve: None,
        };
        if channel.children.is_empty() {
            players.play(note(index));
        } else {
            for &child in &channel.children {
                players.play(note(child));
            }
            // Controllers may follow the layer itself.
            players.rules.tap(index, key, velocity, None);
        }
    }

    /// Expression of a live note on a channel, or on each child of a layer.
    fn note_expression(&mut self, index: u32, key: u8, kind: ExpressionKind, value: f32) {
        let Some(channel) = self.song.channels.get(index as usize) else {
            return;
        };
        let single = [index];
        let targets = if channel.children.is_empty() {
            &single[..]
        } else {
            &channel.children[..]
        };
        for &target in targets {
            if let Some(slot) = self
                .song
                .channels
                .get(target as usize)
                .and_then(|channel| channel.instrument)
            {
                self.processors.express_live(slot, key, kind, value);
            }
        }
    }

    /// Ends a live note on a channel, or on each child of a layer.
    fn note_off(&mut self, index: u32, key: u8) {
        let Some(channel) = self.song.channels.get(index as usize) else {
            return;
        };
        let single = [index];
        let targets = if channel.children.is_empty() {
            &single[..]
        } else {
            &channel.children[..]
        };
        self.rules.release_tap(index, key);
        for &target in targets {
            self.rules.release_tap(target, key);
            if let Some(slot) = self
                .song
                .channels
                .get(target as usize)
                .and_then(|c| c.instrument)
            {
                self.processors.note_off(slot, key);
            }
            self.voices.release_where(|voice| {
                voice.origin == VoiceOrigin::Live && voice.channel == target && voice.key == key
            });
        }
    }
}

/// Whether a live note on channel `index` of `song` reaches `slot`.
fn plays_slot(song: &RenderSong, index: u32, slot: u32) -> bool {
    let Some(channel) = song.channels.get(index as usize) else {
        return false;
    };
    if channel.children.is_empty() {
        return channel.instrument == Some(slot);
    }
    channel.children.iter().any(|&child| {
        song.channels
            .get(child as usize)
            .is_some_and(|child| child.instrument == Some(slot))
    })
}
