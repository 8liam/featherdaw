//! The tremolo processor.
//!
//! With Sync on a note length, the LFO follows the host's beat: at each
//! block start where the song moved (or playback started) the beat counter
//! jumps to the song position, so a cycle always starts on the grid, and
//! between blocks or while stopped it runs on at the tempo. With Sync off
//! it runs free at Rate. The right channel reads the LFO `Stereo phase`
//! of a cycle ahead. Every gain glides over `DECLICK_MS` so hard shapes do
//! not click.

use super::config::*;
use super::shape::{pan_gains, tremolo_gain, wave};
use crate::builtin::dsp::{
    MS_PER_SECOND, NOTE_BEATS, NOTE_LABELS, SmoothedParam, db_to_lin, note_index,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, metered_effect_factory,
    percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::{CHANNELS, SECONDS_PER_MINUTE};
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the tremolo.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(TREMOLO_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Tremolo::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::choice(MODE, MODE_NAME, MODE_LABELS, 0),
        ParamDescriptor::choice(SYNC, SYNC_NAME, &NOTE_LABELS, SYNC_DEFAULT),
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        ParamDescriptor::choice(SHAPE, SHAPE_NAME, SHAPE_LABELS, SHAPE_SINE),
        percent_param(SMOOTH, SMOOTH_NAME, SMOOTH_RANGE, SMOOTH_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        percent_param(PHASE, PHASE_NAME, PHASE_RANGE, PHASE_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// One channel's sample-and-hold and gain glide.
#[derive(Clone, Copy)]
struct Channel {
    /// Cycle the held value was drawn in.
    cycle: i64,
    /// Held value and where the glide toward it has got.
    held: f64,
    glided: f64,
    gain: f64,
}

impl Channel {
    const IDLE: Self = Self {
        cycle: i64::MIN,
        held: 0.0,
        glided: 0.0,
        gain: 1.0,
    };
}

pub(super) struct Tremolo {
    rate: f64,
    pan: bool,
    sync: usize,
    rate_hz: f64,
    shape: usize,
    smooth: f64,
    depth: f64,
    phase: f64,
    output: SmoothedParam,
    declick: f64,
    /// Beat counter of synced mode, and LFO cycles of free mode.
    beat: f64,
    free: f64,
    last_position: f64,
    was_playing: bool,
    seed: u32,
    /// The gains start at their first target after a reset, not glide to it.
    settled: bool,
    channels: [Channel; CHANNELS],
}

impl Tremolo {
    pub(super) fn new() -> Self {
        let mut tremolo = Self {
            rate: DEFAULT_SAMPLE_RATE,
            pan: false,
            sync: SYNC_DEFAULT,
            rate_hz: RATE_DEFAULT,
            shape: SHAPE_SINE,
            smooth: SMOOTH_DEFAULT,
            depth: DEPTH_DEFAULT,
            phase: PHASE_DEFAULT,
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            declick: 0.0,
            beat: 0.0,
            free: 0.0,
            last_position: 0.0,
            was_playing: false,
            seed: HOLD_SEED,
            settled: false,
            channels: [Channel::IDLE; CHANNELS],
        };
        tremolo.update();
        tremolo
    }

    fn update(&mut self) {
        let frames = (DECLICK_MS * self.rate / MS_PER_SECOND).max(1.0);
        self.declick = 1.0 - (-1.0 / frames).exp();
    }

    /// Length of a synced cycle in beats, or `None` when Sync is off.
    fn note_beats(&self) -> Option<f64> {
        NOTE_BEATS
            .get(self.sync)
            .copied()
            .filter(|beats| *beats > 0.0)
    }

    /// Follows the host clock at block starts and runs free otherwise.
    fn follow(&mut self, transport: &TransportInfo) {
        let moved = transport.position_beats != self.last_position;
        if transport.playing && (moved || !self.was_playing) {
            self.beat = transport.position_beats;
        }
        self.last_position = transport.position_beats;
        self.was_playing = transport.playing;
    }

    /// A random value in -1 to 1.
    fn draw(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        f64::from(self.seed) / f64::from(u32::MAX) * 2.0 - 1.0
    }

    /// The LFO of `channel` at `cycles` (whole cycles run so far), -1 to 1.
    /// `glide` is the sample-and-hold glide coefficient.
    #[inline]
    fn lfo(&mut self, channel: usize, cycles: f64, glide: f64) -> f64 {
        if self.shape != SHAPE_HOLD {
            return wave(self.shape, cycles.rem_euclid(1.0), self.smooth);
        }
        let cycle = cycles.floor() as i64;
        if self.channels[channel].cycle != cycle {
            let held = self.draw();
            let state = &mut self.channels[channel];
            if state.cycle == i64::MIN {
                state.glided = held;
            }
            state.cycle = cycle;
            state.held = held;
        }
        let state = &mut self.channels[channel];
        state.glided += (state.held - state.glided) * glide;
        state.glided
    }
}

impl Effect for Tremolo {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.free = 0.0;
        self.seed = HOLD_SEED;
        self.settled = false;
        self.channels = [Channel::IDLE; CHANNELS];
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let clamp = |range: (f64, f64)| value.clamp(range.0, range.1);
        let index = |labels: &[&str]| value.round().clamp(0.0, (labels.len() - 1) as f64) as usize;
        match id {
            MODE => self.pan = index(MODE_LABELS) == MODE_PAN,
            SYNC => self.sync = note_index(value),
            RATE => self.rate_hz = clamp(RATE_RANGE),
            SHAPE => self.shape = index(SHAPE_LABELS),
            SMOOTH => self.smooth = clamp(SMOOTH_RANGE),
            DEPTH => self.depth = clamp(DEPTH_RANGE),
            PHASE => self.phase = clamp(PHASE_RANGE),
            OUTPUT => self.output.set(db_to_lin(clamp(OUTPUT_RANGE) as f32)),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        self.follow(transport);
        let tempo = if transport.tempo > 0.0 {
            transport.tempo
        } else {
            FALLBACK_TEMPO
        };
        let beats_per_frame = tempo / SECONDS_PER_MINUTE / self.rate;
        let synced = self.note_beats();
        let cycle_frames = synced.map_or(self.rate / self.rate_hz, |beats| beats / beats_per_frame);
        let glide_frames = (self.smooth * HOLD_GLIDE * cycle_frames).max(1.0);
        let glide = if glide_frames > 1.0 {
            1.0 - (-1.0 / glide_frames).exp()
        } else {
            1.0
        };
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let cycles = synced.map_or(self.free, |beats| self.beat / beats);
            self.beat += beats_per_frame;
            self.free += 1.0 / cycle_frames;
            let targets = if self.pan {
                pan_gains(self.lfo(0, cycles, glide), self.depth)
            } else {
                let lead = self.phase;
                [
                    tremolo_gain(self.lfo(0, cycles, glide), self.depth),
                    tremolo_gain(self.lfo(1, cycles + lead, glide), self.depth),
                ]
            };
            let declick = if self.settled { self.declick } else { 1.0 };
            self.settled = true;
            for (state, target) in self.channels.iter_mut().zip(targets) {
                state.gain += (target - state.gain) * declick;
            }
            let output = f64::from(self.output.peek(frame));
            out_left[frame] = (f64::from(*left) * self.channels[0].gain * output) as f32;
            out_right[frame] = (f64::from(*right) * self.channels[1].gain * output) as f32;
        }
        self.output.advance(in_left.len());
        let flush = |value: f64| if value.abs() < GAIN_FLOOR { 0.0 } else { value };
        for state in &mut self.channels {
            state.gain = flush(state.gain);
            state.glided = flush(state.glided);
        }
    }
}
