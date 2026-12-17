//! The Grain Haze processor.
//!
//! The input is written into a circular stereo buffer. A scheduler starts
//! windowed grains at `Density` per second with a little timing jitter. Each
//! grain reads the buffer some way behind the write head, at a rate set by
//! `Pitch` plus a random offset that `Scale Lock` can snap to a scale, maybe
//! backwards, panned at random. `Freeze` stops the writes, so grains keep
//! reading the same audio. `Feedback` writes the low-passed, soft-clipped wet
//! signal back into the buffer. Every buffer is allocated in `prepare`.

use std::f64::consts::{FRAC_PI_4, SQRT_2};

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, flush_denormal, one_pole_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, is_on, ms_linear_param, ms_param,
    percent_param, toggle_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::builtin::grain::{WINDOW_LABELS, window};
use crate::builtin::instrument::{Noise, ratio};
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry of Grain Haze.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(GRAINHAZE_ID, NAME, params, || {
        Box::new(EffectProcessor::new(GrainHaze::new()))
    })
}

pub(super) fn params() -> Vec<ParamDescriptor> {
    vec![
        ms_param(BUFFER, BUFFER_NAME, BUFFER_RANGE, BUFFER_DEFAULT),
        ms_param(SIZE, SIZE_NAME, SIZE_RANGE, SIZE_DEFAULT),
        ParamDescriptor::continuous(
            DENSITY,
            DENSITY_NAME,
            DENSITY_RANGE,
            DENSITY_DEFAULT,
            ParamUnit::None,
            ParamCurve::Logarithmic,
        ),
        ms_linear_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        semitone_param(PITCH, PITCH_NAME, PITCH_RANGE, PITCH_DEFAULT),
        semitone_param(
            RANDOM_PITCH,
            RANDOM_PITCH_NAME,
            RANDOM_PITCH_RANGE,
            RANDOM_PITCH_DEFAULT,
        ),
        ParamDescriptor::choice(SCALE, SCALE_NAME, &SCALE_LABELS, SCALE_DEFAULT),
        percent_param(REVERSE, REVERSE_NAME, REVERSE_RANGE, REVERSE_DEFAULT),
        toggle_param(FREEZE, FREEZE_NAME, false),
        percent_param(FEEDBACK, FEEDBACK_NAME, FEEDBACK_RANGE, FEEDBACK_DEFAULT),
        percent_param(STEREO, STEREO_NAME, STEREO_RANGE, STEREO_DEFAULT),
        ParamDescriptor::choice(WINDOW, WINDOW_NAME, &WINDOW_LABELS, WINDOW_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

fn semitone_param(id: u32, name: &'static str, range: (f64, f64), default: f64) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Semitones,
        ParamCurve::Linear,
    )
}

/// The value range of each parameter, by id, for clamping.
fn range(id: u32) -> Option<(f64, f64)> {
    let choice_top = |labels: usize| (0.0, labels.saturating_sub(1) as f64);
    Some(match id {
        BUFFER => BUFFER_RANGE,
        SIZE => SIZE_RANGE,
        DENSITY => DENSITY_RANGE,
        SPREAD => SPREAD_RANGE,
        PITCH => PITCH_RANGE,
        RANDOM_PITCH => RANDOM_PITCH_RANGE,
        SCALE => choice_top(SCALE_LABELS.len()),
        REVERSE => REVERSE_RANGE,
        FREEZE => (0.0, 1.0),
        FEEDBACK => FEEDBACK_RANGE,
        STEREO => STEREO_RANGE,
        WINDOW => choice_top(WINDOW_LABELS.len()),
        MIX => MIX_RANGE,
        _ => return None,
    })
}

/// `semitones` snapped to the nearest step of `scale`, counted from the
/// input's own pitch. Off leaves it alone.
pub(super) fn snap(scale: usize, semitones: f64) -> f64 {
    let steps = match scale {
        SCALE_MAJOR => MAJOR_STEPS,
        SCALE_MINOR => MINOR_STEPS,
        SCALE_PENTATONIC => PENTATONIC_STEPS,
        SCALE_CHROMATIC => CHROMATIC_STEPS,
        _ => return semitones,
    };
    let octave = (semitones / f64::from(OCTAVE)).floor() as i32;
    let mut best = semitones.round();
    let mut distance = f64::INFINITY;
    for octave in octave - 1..=octave + 1 {
        for step in steps {
            let candidate = f64::from(octave * OCTAVE + step);
            let gap = (candidate - semitones).abs();
            if gap < distance {
                distance = gap;
                best = candidate;
            }
        }
    }
    best
}

#[derive(Clone, Copy, Default)]
pub(super) struct Grain {
    pub(super) active: bool,
    /// Frames behind the newest written frame.
    delay: f64,
    /// Buffer frames per output frame; negative plays backwards.
    step: f64,
    age: f64,
    length: f64,
    gains: [f64; CHANNELS],
    /// The grain's pitch offset in semitones, after the scale lock.
    pub(super) semitones: f64,
}

pub(super) struct GrainHaze {
    rate: f64,
    params: [f64; PARAM_COUNT],
    buffer: [Vec<f32>; CHANNELS],
    /// Index the next input frame is written to.
    write: usize,
    pub(super) grains: [Grain; GRAINS],
    noise: Noise,
    /// Frames until the next grain.
    timer: f64,
    mix: SmoothedParam,
    feedback_state: [f32; CHANNELS],
    feedback_coef: f32,
}

impl GrainHaze {
    pub(super) fn new() -> Self {
        let mut params = [0.0; PARAM_COUNT];
        for descriptor in self::params() {
            params[descriptor.id.0 as usize] = descriptor.default;
        }
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            params,
            buffer: [Vec::new(), Vec::new()],
            write: 0,
            grains: [Grain::default(); GRAINS],
            noise: Noise::seeded(SEED),
            timer: 0.0,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            feedback_state: [0.0; CHANNELS],
            feedback_coef: 1.0,
        }
    }

    fn param(&self, id: u32) -> f64 {
        self.params[id as usize]
    }

    fn capacity(&self) -> usize {
        self.buffer[0].len()
    }

    /// Frames of the buffer in use, at most its capacity.
    fn length(&self) -> f64 {
        let frames = self.param(BUFFER) * 0.001 * self.rate;
        frames.min(self.capacity() as f64 - GUARD_FRAMES)
    }

    fn frozen(&self) -> bool {
        is_on(self.param(FREEZE))
    }

    /// Starts a grain, unless every grain is busy.
    fn spawn(&mut self) {
        let Some(slot) = self.grains.iter().position(|grain| !grain.active) else {
            return;
        };
        let scale = self.param(SCALE).round() as usize;
        let semitones = snap(
            scale,
            self.param(PITCH) + self.noise.next() * self.param(RANDOM_PITCH),
        );
        let mut step = ratio(semitones);
        if 0.5 + 0.5 * self.noise.next() < self.param(REVERSE) {
            step = -step;
        }
        let span = self.length();
        let mut length = (self.param(SIZE) * 0.001 * self.rate).max(2.0);
        let spread = 0.5 + 0.5 * self.noise.next();
        let spread = spread * self.param(SPREAD) * 0.001 * self.rate;
        let delay = if self.frozen() {
            // The head stands still: a forward grain must end behind it,
            // and the read wraps inside the frozen window.
            (GUARD_FRAMES + (step * length).max(0.0) + spread).rem_euclid(span)
        } else {
            // The head moves one frame per frame, so the read drifts by
            // `1 - step` per frame. The whole span must stay in the window.
            let drift = 1.0 - step;
            let room = span - 2.0 * GUARD_FRAMES;
            if drift.abs() * length > room {
                length = (room / drift.abs()).max(2.0);
            }
            let earliest = GUARD_FRAMES + (-drift * length).max(0.0);
            let latest = span - GUARD_FRAMES - (drift * length).max(0.0);
            (earliest + spread).min(latest).max(earliest)
        };
        let pan = self.noise.next() * self.param(STEREO);
        let angle = (pan + 1.0) * FRAC_PI_4;
        self.grains[slot] = Grain {
            active: true,
            delay,
            step,
            age: 0.0,
            length,
            gains: [angle.cos() * SQRT_2, angle.sin() * SQRT_2],
            semitones,
        };
    }

    /// The buffer `delay` frames behind the newest written frame.
    fn read(&self, delay: f64) -> [f64; CHANNELS] {
        let capacity = self.capacity();
        let position = (self.write as f64 - 1.0 - delay).rem_euclid(capacity as f64);
        let index = (position as usize).min(capacity - 1);
        let next = (index + 1) % capacity;
        let fraction = position - index as f64;
        std::array::from_fn(|channel| {
            let a = f64::from(self.buffer[channel][index]);
            let b = f64::from(self.buffer[channel][next]);
            a + (b - a) * fraction
        })
    }

    /// One frame of the summed grains.
    fn grains_frame(
        &mut self,
        shape: usize,
        gain: f64,
        frozen: bool,
        span: f64,
    ) -> [f64; CHANNELS] {
        let mut wet = [0.0; CHANNELS];
        let limit = self.capacity() as f64 - GUARD_FRAMES;
        for index in 0..GRAINS {
            let grain = self.grains[index];
            if !grain.active {
                continue;
            }
            let level = window(shape, grain.age / grain.length) * gain;
            let frame = self.read(grain.delay);
            for channel in 0..CHANNELS {
                wet[channel] += frame[channel] * level * grain.gains[channel];
            }
            let grain = &mut self.grains[index];
            grain.age += 1.0;
            if frozen {
                grain.delay = (grain.delay - grain.step).rem_euclid(span);
            } else {
                grain.delay += 1.0 - grain.step;
            }
            if grain.age >= grain.length || grain.delay < 0.0 || grain.delay > limit {
                grain.active = false;
            }
        }
        wet
    }
}

impl Effect for GrainHaze {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        let capacity =
            (MAX_BUFFER_SECONDS * sample_rate).ceil() as usize + 2 * GUARD_FRAMES as usize;
        self.buffer = [vec![0.0; capacity], vec![0.0; capacity]];
        // The step toward the input per frame: one minus the pole.
        self.feedback_coef = 1.0 - one_pole_coef(FEEDBACK_CUTOFF_HZ, sample_rate);
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.buffer {
            channel.fill(0.0);
        }
        self.write = 0;
        self.grains = [Grain::default(); GRAINS];
        self.noise = Noise::seeded(SEED);
        self.timer = 0.0;
        self.feedback_state = [0.0; CHANNELS];
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let Some((low, high)) = range(id) else {
            return;
        };
        if value.is_nan() {
            return;
        }
        let value = value.clamp(low, high);
        self.params[id as usize] = value;
        if id == MIX {
            self.mix.set(value as f32);
        }
    }

    fn render(
        &mut self,
        [in_left, in_right]: [&[f32]; CHANNELS],
        [out_left, out_right]: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        if self.capacity() == 0 {
            out_left.copy_from_slice(in_left);
            out_right.copy_from_slice(in_right);
            return;
        }
        let frozen = self.frozen();
        let span = self.length();
        let shape = self.param(WINDOW).round() as usize;
        let density = self.param(DENSITY);
        let interval = self.rate / density;
        let overlap = (density * self.param(SIZE) * 0.001).max(1.0);
        let gain = 1.0 / overlap.sqrt();
        let feedback = self.param(FEEDBACK) as f32;
        let frames = in_left.len();
        for frame in 0..frames {
            self.timer -= 1.0;
            if self.timer <= 0.0 {
                let jitter = (1.0 + TIMING_JITTER * self.noise.next()).max(MIN_INTERVAL);
                self.timer += interval * jitter;
                self.spawn();
            }
            let wet = self.grains_frame(shape, gain, frozen, span);
            let dry = [in_left[frame], in_right[frame]];
            let wet = wet.map(|sample| flush_denormal(sample as f32));
            if !frozen {
                let capacity = self.capacity();
                for channel in 0..CHANNELS {
                    let state = &mut self.feedback_state[channel];
                    *state = flush_denormal(*state + self.feedback_coef * (wet[channel] - *state));
                    let returned = (*state * feedback).tanh();
                    self.buffer[channel][self.write] = flush_denormal(dry[channel] + returned);
                }
                self.write = (self.write + 1) % capacity;
            }
            let mix = self.mix.peek(frame);
            out_left[frame] = dry[0] * (1.0 - mix) + wet[0] * mix;
            out_right[frame] = dry[1] * (1.0 - mix) + wet[1] * mix;
        }
        self.mix.advance(frames);
    }
}
