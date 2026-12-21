//! The crusher processor.
//!
//! Per frame: a clock running at the target rate decides whether to take a
//! new sample (both channels together) or hold the last one; each taken
//! sample is quantized with optional dither. Then the smoothing low-pass,
//! output gain and mix.

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, SmoothedParam, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, hz_param,
    metered_effect_factory, number_param, percent_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the crusher.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(CRUSHER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Crusher::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(CRUSHER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Crusher::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        number_param(BITS, BITS_NAME, BITS_RANGE, BITS_DEFAULT),
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        percent_param(DITHER, DITHER_NAME, DITHER_RANGE, DITHER_DEFAULT),
        percent_param(JITTER, JITTER_NAME, JITTER_RANGE, JITTER_DEFAULT),
        hz_param(SMOOTH, SMOOTH_NAME, SMOOTH_RANGE, SMOOTH_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// Deterministic white noise in -1..1.
struct Noise(u32);

impl Noise {
    #[inline]
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub(super) struct Crusher {
    rate: f64,
    bits: f64,
    target: f64,
    dither: f32,
    jitter: f64,
    smooth: f64,
    /// Quantization steps per unit, or 0 when quantizing is off.
    levels: f32,
    /// Clock phase and the length of the current hold, in target periods.
    phase: f64,
    period: f64,
    held: [f32; CHANNELS],
    noise: Noise,
    filters: [Biquad; CHANNELS],
    output: SmoothedParam,
    mix: SmoothedParam,
}

impl Crusher {
    pub(super) fn new() -> Self {
        let mut crusher = Self {
            rate: DEFAULT_SAMPLE_RATE,
            bits: BITS_DEFAULT,
            target: RATE_DEFAULT,
            dither: DITHER_DEFAULT as f32,
            jitter: JITTER_DEFAULT,
            smooth: SMOOTH_DEFAULT,
            levels: 0.0,
            phase: 1.0,
            period: 1.0,
            held: [0.0; CHANNELS],
            noise: Noise(NOISE_SEED),
            filters: [Biquad::new(); CHANNELS],
            output: SmoothedParam::new(1.0),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
        };
        crusher.update();
        crusher
    }

    fn update(&mut self) {
        // Half the levels per side: 1 bit is just the sign.
        self.levels = 2.0_f64.powf(self.bits - 1.0) as f32;
        let coeffs = Coeffs::low_pass(self.smooth.min(self.rate * 0.45), SMOOTH_Q, self.rate);
        for filter in &mut self.filters {
            filter.set(coeffs);
        }
    }

    #[inline]
    fn quantize(&mut self, sample: f32) -> f32 {
        let dither = if self.dither > 0.0 {
            // Triangular dither, up to one step either way.
            (self.noise.next() + self.noise.next()) * 0.5 * self.dither
        } else {
            0.0
        };
        (sample * self.levels + dither).round() / self.levels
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

impl Effect for Crusher {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for param in [&mut self.output, &mut self.mix] {
            param.set_rate(sample_rate);
            param.snap();
        }
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.phase = 1.0;
        self.period = 1.0;
        self.held = [0.0; CHANNELS];
        self.noise = Noise(NOISE_SEED);
        self.filters.iter_mut().for_each(Biquad::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            BITS => {
                self.bits = limit(value, BITS_RANGE, BITS_DEFAULT);
                self.update();
            }
            RATE => self.target = limit(value, RATE_RANGE, RATE_DEFAULT),
            DITHER => self.dither = limit(value, DITHER_RANGE, DITHER_DEFAULT) as f32,
            JITTER => self.jitter = limit(value, JITTER_RANGE, JITTER_DEFAULT),
            SMOOTH => {
                self.smooth = limit(value, SMOOTH_RANGE, SMOOTH_DEFAULT);
                self.update();
            }
            OUTPUT => self
                .output
                .set(db_to_lin(limit(value, OUTPUT_RANGE, OUTPUT_DEFAULT) as f32)),
            MIX => self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let step = (self.target / self.rate).min(1.0);
        let open = self.smooth >= SMOOTH_OPEN;
        for frame in 0..left_in.len() {
            let dry = [left_in[frame], right_in[frame]];
            self.phase += step;
            if self.phase >= self.period {
                self.phase -= self.period;
                self.period = 1.0 + self.jitter * JITTER_SPAN * f64::from(self.noise.next());
                for channel in 0..CHANNELS {
                    self.held[channel] = self.quantize(dry[channel]);
                }
            }
            let output = self.output.peek(frame);
            let mix = self.mix.peek(frame);
            for (channel, out) in [&mut left_out[frame], &mut right_out[frame]]
                .into_iter()
                .enumerate()
            {
                let mut wet = self.held[channel];
                if !open {
                    wet = self.filters[channel].process(wet);
                }
                *out = dry[channel] * (1.0 - mix) + wet * output * mix;
            }
        }
        let frames = left_in.len();
        self.output.advance(frames);
        self.mix.advance(frames);
    }
}
