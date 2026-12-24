//! Everything the audio thread owns.

mod automation;
mod commands;
mod controllers;
mod monitor;
mod recording;
pub(crate) mod trash;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::audio::RecordingPosition;
use studio_core::{
    EngineCommand, EngineState, MAX_AUTOMATION_LANES, MAX_CHANNELS, MAX_PEAK_CONTROLLER_TARGETS,
    MAX_PEAK_CONTROLLERS, PPQ, RenderSong, Tick,
};
use studio_plugin::TransportInfo;
use studio_plugin::config::DEADLINE_SHARE;

use self::automation::AppliedAutomation;
use self::trash::Trash;
use super::scheduler::{Scheduler, Stage, exact_playhead, playhead};
use super::transport::Transport;
use crate::config::{
    COMMAND_QUEUE_CAPACITY, CPU_LOAD_SMOOTHING, GARBAGE_QUEUE_CAPACITY, MAX_BLOCK_FRAMES,
    OUTPUT_CHANNELS, XRUN_GAP_FACTOR,
};
use crate::driver::StreamSignals;
use crate::handle::EngineHandle;
use crate::metronome::click::Metronome;
use crate::mixer::meter::{decay_over, fall};
use crate::mixer::mixer::Mixer;
use crate::preview::preview::Preview;
use crate::processors::rack::ProcessorRack;
use crate::voice::pool::VoicePool;
use crate::voice::rules::VoiceRules;

/// Renders the song one block at a time.
pub struct Renderer {
    sample_rate: u32,
    max_block: usize,
    commands: rtrb::Consumer<EngineCommand>,
    state: triple_buffer::Input<EngineState>,
    trash: Trash,
    song: Box<RenderSong>,
    transport: Transport,
    scheduler: Scheduler,
    recording: Option<recording::Recording>,
    voices: VoicePool,
    /// Cut groups, mono, portamento and arpeggiator state.
    rules: VoiceRules,
    mixer: Mixer,
    processors: ProcessorRack,
    automated: Vec<AppliedAutomation>,
    /// What each internal controller remembers between stretches.
    controller_state: [controllers::ControllerState; MAX_PEAK_CONTROLLERS],
    /// Seconds rendered since the engine started, for formula controllers.
    clock: f64,
    preview: Preview,
    /// Live input and the tracks that hear it.
    monitor: monitor::Monitor,
    metronome: Metronome,
    /// Mono click bus, added after the master strip and its latency.
    clicks: Vec<f32>,
    /// Live pitch bend of each sampler channel, in semitones.
    bends: [f32; MAX_CHANNELS],
    /// Peak per channel in the current block.
    block_activity: [f32; MAX_CHANNELS],
    activity: [f32; MAX_CHANNELS],
    cpu_load: f32,
    /// Underruns seen in the callback timing.
    xruns: u32,
    signals: Arc<StreamSignals>,
    /// Calls to `render` so far, published as `EngineState::callbacks`.
    callbacks: u64,
    /// Start and length in seconds of the previous callback. Empty after one
    /// that took too long, so its underrun is not counted again when the
    /// next callback comes late.
    previous: Option<(Instant, f64)>,
}

impl Renderer {
    /// Creates a renderer and the handle that controls it. Needs no device.
    pub fn new(sample_rate: u32, max_block_frames: usize) -> (Renderer, EngineHandle) {
        let sample_rate = sample_rate.max(1);
        let max_block = max_block_frames.clamp(1, MAX_BLOCK_FRAMES);
        let (command_tx, command_rx) = rtrb::RingBuffer::new(COMMAND_QUEUE_CAPACITY);
        let (garbage_tx, garbage_rx) = rtrb::RingBuffer::new(GARBAGE_QUEUE_CAPACITY);
        let (state_in, state_out) = triple_buffer::triple_buffer(&EngineState::default());
        let (mixer, delay_feeder) = Mixer::new(sample_rate, max_block);
        let signals = Arc::new(StreamSignals::default());
        let renderer = Renderer {
            sample_rate,
            max_block,
            commands: command_rx,
            state: state_in,
            trash: Trash::new(garbage_tx),
            song: Box::default(),
            transport: Transport::new(sample_rate),
            scheduler: Scheduler::new(),
            recording: None,
            voices: VoicePool::new(sample_rate),
            rules: VoiceRules::new(),
            mixer,
            processors: ProcessorRack::new(sample_rate, max_block),
            automated: Vec::with_capacity(
                MAX_AUTOMATION_LANES + MAX_PEAK_CONTROLLERS * MAX_PEAK_CONTROLLER_TARGETS,
            ),
            controller_state: [controllers::ControllerState::default(); MAX_PEAK_CONTROLLERS],
            clock: 0.0,
            preview: Preview::new(sample_rate),
            monitor: monitor::Monitor::new(max_block),
            metronome: Metronome::new(sample_rate),
            clicks: vec![0.0; max_block],
            bends: [0.0; MAX_CHANNELS],
            block_activity: [0.0; MAX_CHANNELS],
            activity: [0.0; MAX_CHANNELS],
            cpu_load: 0.0,
            xruns: 0,
            signals: Arc::clone(&signals),
            callbacks: 0,
            previous: None,
        };
        let handle = EngineHandle::new(
            command_tx,
            state_out,
            garbage_rx,
            delay_feeder,
            Arc::clone(&renderer.processors.non_finite_output),
            signals,
        );
        (renderer, handle)
    }

    /// Fills `out` with interleaved stereo. The only function the callback calls.
    pub fn render(&mut self, out: &mut [f32]) {
        self.render_at(out, Instant::now());
    }

    /// Renders an offline block and reports the frame where the arrangement ended.
    pub(crate) fn render_export_block(&mut self, out: &mut [f32]) -> Option<usize> {
        self.render_blocks_at(out, Instant::now())
    }

    /// Applies queued commands and sizes the delay lines for them on this
    /// thread. For offline rendering, where allocating is allowed.
    pub(crate) fn settle_offline(&mut self) {
        self.trash.flush();
        self.drain_commands();
        self.mixer.fit_delays(&self.processors);
    }

    /// Frames the output trails the song because of plugin latency, as of
    /// the last block.
    pub(crate) fn output_latency(&self) -> usize {
        self.mixer.latency()
    }

    pub(crate) fn render_at(&mut self, out: &mut [f32], playback: Instant) {
        self.render_blocks_at(out, playback);
    }

    fn render_blocks_at(&mut self, out: &mut [f32], playback: Instant) -> Option<usize> {
        let started = Instant::now();
        let frames = out.len() / OUTPUT_CHANNELS;
        let (whole, rest) = out.split_at_mut(frames * OUTPUT_CHANNELS);
        rest.fill(0.0);
        // One deadline for all, so waits cannot add up past it.
        self.processors.deadline = Some(
            started
                + Duration::from_secs_f64(
                    frames as f64 / f64::from(self.sample_rate.max(1)) * DEADLINE_SHARE,
                ),
        );
        self.processors.missed_deadline = false;

        self.trash.flush();
        self.reap();
        self.drain_commands();
        let mut playback = playback;
        let mut song_end = None;
        let mut offset = 0;
        for block in whole.chunks_mut(self.max_block * OUTPUT_CHANNELS) {
            if let Some(end) = self.render_block(block, playback) {
                song_end = Some(offset + end);
            }
            offset += block.len() / OUTPUT_CHANNELS;
            playback += Duration::from_secs_f64(
                (block.len() / OUTPUT_CHANNELS) as f64 / f64::from(self.sample_rate),
            );
        }
        self.measure(started, frames);
        self.callbacks = self.callbacks.wrapping_add(1);
        self.publish();
        song_end
    }

    fn render_block(&mut self, out: &mut [f32], playback: Instant) -> Option<usize> {
        let frames = out.len() / OUTPUT_CHANNELS;
        self.mixer.clear(frames);
        self.clicks[..frames].fill(0.0);
        self.block_activity.fill(0.0);
        self.processors.transport = self.transport_info();

        let split_gains = self.split_gain_automation();
        let mut song_end = None;
        let mut offset = 0;
        self.monitor.print_from = 0;
        while offset < frames {
            let mut length = frames - offset;
            if self.recording.is_some() {
                let position =
                    playback + Duration::from_secs_f64(offset as f64 / f64::from(self.sample_rate));
                length = self.advance_count_in(length, position);
                self.start_print(offset, position);
            }
            let event_offset = if split_gains { 0 } else { offset };
            if self.automating() {
                self.automate(event_offset);
                length = length.min(self.automation_interval());
            }
            if split_gains {
                self.processors.transport = self.transport_info();
            }
            if self.loop_due() {
                self.loop_back();
            }
            if self.transport.playing
                && let Some(action) = self.scheduler.take_marker(&self.transport, &self.song)
            {
                self.at_marker(action);
            }
            if self.transport.playing {
                self.processors.release_due(event_offset);
                let (scheduler, transport, mut stage) = self.stage(event_offset);
                if scheduler.dispatch(transport, &mut stage) {
                    length = length.min(scheduler.next_event_in(transport, stage.song));
                    let frames_per_tick = transport.frames_per_tick();
                    let mut players = stage.players();
                    players.fire_arps(event_offset, frames_per_tick);
                    if let Some(next) = players.rules.arps.next_in() {
                        length = length.min(usize::try_from(next.max(1)).unwrap_or(usize::MAX));
                    }
                } else {
                    // Notes end with their clips, so voices are left to finish.
                    song_end = Some(offset);
                    stage.rules.reset();
                    transport.playing = false;
                    transport.seek(0.0);
                }
            }
            self.voices.render(
                &self.song.channels,
                &self.bends,
                &mut self.mixer,
                offset,
                length,
                &mut self.block_activity,
            );
            self.preview.render(&mut self.mixer, offset, length);
            self.metronome
                .render(&mut self.clicks[offset..offset + length]);
            if self.transport.playing {
                self.transport.advance(length);
            }
            self.processors.follow_curves(
                event_offset,
                length,
                self.transport.frames_per_tick(),
                &self.song.curves,
            );
            self.processors.advance_held(event_offset, length);
            self.rules.arps.advance(length as u64);
            if split_gains {
                self.mix(
                    &mut out[offset * OUTPUT_CHANNELS..(offset + length) * OUTPUT_CHANNELS],
                    offset,
                );
            }
            self.reap();
            offset += length;
        }

        if !split_gains {
            self.mix(out, 0);
        }
        let decay = decay_over(frames, self.sample_rate);
        for (level, block) in self.activity.iter_mut().zip(&self.block_activity) {
            *level = fall(*level, *block, decay);
        }
        song_end
    }

    fn mix(&mut self, out: &mut [f32], offset: usize) {
        let frames = out.len() / OUTPUT_CHANNELS;
        self.mixer.prepare(offset, frames, &self.processors);
        self.render_instruments(offset, frames);
        self.add_monitor(offset, frames);
        let clicks = &self.clicks[offset..offset + frames];
        self.mixer
            .process(out, clicks, offset, &mut self.processors);
        self.push_print(offset, frames);
        self.processors.finish_block();
        self.follow_controllers(frames);
    }

    /// Runs every instrument channel's processor into its mixer bus.
    fn render_instruments(&mut self, offset: usize, frames: usize) {
        for index in 0..self.song.channels.len() {
            let Some(slot) = self.mixer.instrument(index) else {
                continue;
            };
            let forward = self.song.channels[index]
                .voice
                .note_target
                .map(|track| usize::from(track.0));
            let peak =
                self.processors
                    .run_instrument(slot, forward, self.mixer.instrument_out(frames));
            self.mixer.add_instrument(index, offset, frames);
            if let Some(level) = self.block_activity.get_mut(index) {
                *level = level.max(peak.left).max(peak.right);
            }
        }
    }

    fn transport_info(&self) -> TransportInfo {
        TransportInfo {
            playing: self.transport.playing,
            tempo: self.transport.tempo().0,
            position_beats: exact_playhead(&self.transport, &self.song) / f64::from(PPQ),
            beats_per_bar: self.song.time_signature.numerator,
        }
    }

    /// Seconds to the playhead. Song mode follows the tempo map; pattern mode
    /// ignores automation, so it uses the current tempo.
    fn position_seconds(&self, playhead: Tick) -> f64 {
        let map = &self.song.tempo_map;
        if self.plays_arrangement() && map.is_automated() {
            map.seconds_at(self.transport.position())
        } else {
            studio_core::TempoMap::constant(self.transport.tempo()).seconds_at_tick(playhead)
        }
    }

    /// Splits the renderer into the scheduler, the transport and what they drive.
    fn stage(&mut self, offset: usize) -> (&mut Scheduler, &mut Transport, Stage<'_>) {
        (
            &mut self.scheduler,
            &mut self.transport,
            Stage {
                song: &self.song,
                voices: &mut self.voices,
                metronome: &mut self.metronome,
                trash: &mut self.trash,
                processors: &mut self.processors,
                rules: &mut self.rules,
                sample_rate: self.sample_rate,
                offset,
            },
        )
    }

    fn reap(&mut self) {
        self.voices.reap(&mut self.trash);
        self.preview.reap(&mut self.trash);
    }

    fn measure(&mut self, started: Instant, frames: usize) {
        let budget = frames as f64 / f64::from(self.sample_rate);
        if budget <= 0.0 {
            return;
        }
        let spent = started.elapsed().as_secs_f64();
        let late = self.previous.is_some_and(|(previous, period)| {
            started.duration_since(previous).as_secs_f64() > period * XRUN_GAP_FACTOR
        });
        let overran = spent > budget || self.processors.missed_deadline;
        if late || overran {
            self.xruns = self.xruns.saturating_add(1);
        }
        self.previous = (!overran).then_some((started, budget));
        let load = (spent / budget) as f32;
        self.cpu_load += (load - self.cpu_load) * CPU_LOAD_SMOOTHING;
    }

    /// Writes every field: the buffer being reused holds an old state.
    fn publish(&mut self) {
        let playhead = playhead(&self.transport, &self.song);
        let position_seconds = self.position_seconds(playhead);
        let state = self.state.input_buffer_mut();
        state.playing = self.transport.playing;
        state.mode = self.transport.mode;
        state.playhead = playhead;
        state.position_seconds = position_seconds;
        state.tempo = self.transport.tempo();
        state.recording = self.recording.as_ref().map(|recording| RecordingPosition {
            origin: recording.origin,
            elapsed: Tick(
                self.transport
                    .tick()
                    .0
                    .saturating_add(self.transport.wrapped_ticks)
                    .saturating_sub(recording.unwrapped_start),
            ),
            started_at: recording.started_at,
        });
        state.cpu_load = self.cpu_load;
        // The device may report the underruns the timing shows. The larger
        // count holds either way, and none counts twice.
        state.xruns = self.xruns.max(self.signals.xruns());
        state.callbacks = self.callbacks;
        self.mixer.meters(&mut state.meters);
        self.mixer.rms(&mut state.rms);
        state.loudness = self.mixer.loudness();
        state.channel_activity = self.activity;
        self.scheduler.launcher.publish(&mut state.launch);
        self.state.publish();
    }
}
