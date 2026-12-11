//! The pitch shifter processor.
//!
//! Each channel writes into a delay line. Two taps half a window apart read
//! it at a delay that a phasor sweeps through the window, at the speed that
//! turns the delay change into the wanted pitch ratio. Hann gains fade each
//! tap out where its delay wraps, and the two gains always sum to one. The
//! mean delay is half a window, which is the reported latency; the dry path
//! is delayed to match.

use std::f64::consts::PI;

use super::config::*;
use crate::builtin::dsp::{DelayLine, SmoothedParam, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, ms_linear_param, number_param,
    percent_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;

/// Registry entry of the pitch shifter.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(PITCH_SHIFTER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(PitchShifter::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::continuous(
            PITCH,
            PITCH_NAME,
            PITCH_RANGE,
            PITCH_DEFAULT,
            ParamUnit::Semitones,
            ParamCurve::Linear,
        ),
        number_param(FINE, FINE_NAME, FINE_RANGE, FINE_DEFAULT),
        ms_linear_param(WINDOW, WINDOW_NAME, WINDOW_RANGE, WINDOW_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

struct Channel {
    line: DelayLine,
}

pub(super) struct PitchShifter {
    rate: f64,
    semitones: f64,
    cents: f64,
    window_ms: f64,
    /// Half the window, in frames. The window is always twice this.
    half: usize,
    /// Phasor step per frame.
    speed: f64,
    phase: f64,
    mix: SmoothedParam,
    channels: [Channel; CHANNELS],
}

impl PitchShifter {
    pub(super) fn new() -> Self {
        let mut shifter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            semitones: PITCH_DEFAULT,
            cents: FINE_DEFAULT,
            window_ms: WINDOW_DEFAULT,
            half: 1,
            speed: 0.0,
            phase: 0.0,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            channels: [(); CHANNELS].map(|()| Channel {
                line: DelayLine::default(),
            }),
        };
        shifter.update();
        shifter
    }

    fn update(&mut self) {
        self.half = (ms_to_frames(self.window_ms, self.rate) / 2).max(1);
        let ratio =
            2.0_f64.powf((self.semitones + self.cents / CENTS_PER_SEMITONE) / SEMITONES_PER_OCTAVE);
        // The delay falls by (ratio - 1) frames per frame, over a window.
        self.speed = (1.0 - ratio) / (2 * self.half) as f64;
    }
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

impl Effect for PitchShifter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        let capacity = ms_to_frames(WINDOW_RANGE.1, sample_rate) + 4;
        for channel in &mut self.channels {
            channel.line.allocate(capacity);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.line.clear();
        }
        self.phase = 0.0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            PITCH => self.semitones = limit(value, PITCH_RANGE, PITCH_DEFAULT),
            FINE => self.cents = limit(value, FINE_RANGE, FINE_DEFAULT),
            WINDOW => self.window_ms = limit(value, WINDOW_RANGE, WINDOW_DEFAULT),
            MIX => {
                self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32);
                return;
            }
            _ => return,
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let window = (2 * self.half) as f64;
        for frame in 0..left_in.len() {
            let taps = [self.phase, (self.phase + 0.5).fract()];
            let gains = taps.map(|tap| (PI * tap).sin().powi(2) as f32);
            let delays = taps.map(|tap| (1.0 + tap * window) as f32);
            let mix = self.mix.peek(frame);
            let dry = [left_in[frame], right_in[frame]];
            let mut out = [0.0; CHANNELS];
            for ((channel, sample), out) in self.channels.iter_mut().zip(dry).zip(&mut out) {
                channel.line.push(sample);
                let wet = gains[0] * channel.line.read_frac(delays[0])
                    + gains[1] * channel.line.read_frac(delays[1]);
                let aligned = channel.line.read(self.half + 1);
                *out = aligned * (1.0 - mix) + wet * mix;
            }
            left_out[frame] = out[0];
            right_out[frame] = out[1];
            self.phase = (self.phase + self.speed).rem_euclid(1.0);
        }
        self.mix.advance(left_in.len());
    }

    fn latency(&self) -> u32 {
        self.half as u32
    }
}
