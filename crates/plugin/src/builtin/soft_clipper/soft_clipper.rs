//! The soft clipper. Below the knee the signal passes untouched; through
//! the knee a tanh curve bends it towards the threshold, which it never
//! passes. The curve runs oversampled, and a clamp after decimation removes
//! the filter's small overshoot, so the threshold is a true ceiling.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin};
use crate::builtin::dynamics_kit::{Factor, Oversampler};
use crate::builtin::effect::{Effect, EffectProcessor, db_param, metered_effect_factory};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(SOFT_CLIPPER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(SoftClipper::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(INPUT, INPUT_NAME, INPUT_RANGE, INPUT_DEFAULT),
        db_param(
            THRESHOLD,
            THRESHOLD_NAME,
            THRESHOLD_RANGE,
            THRESHOLD_DEFAULT,
        ),
        db_param(KNEE, KNEE_NAME, KNEE_RANGE, KNEE_DEFAULT),
        ParamDescriptor::choice(
            OVERSAMPLING,
            OVERSAMPLING_NAME,
            &OVERSAMPLING_LABELS,
            OVERSAMPLING_DEFAULT,
        ),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// The static curve, in linear units.
#[derive(Clone, Copy)]
pub(super) struct Curve {
    threshold: f32,
    /// Where the knee starts.
    linear_until: f32,
    /// Height of the knee, `threshold - linear_until`.
    knee: f32,
}

impl Curve {
    pub(super) fn new(threshold_db: f64, knee_db: f64) -> Self {
        let threshold = db_to_lin(threshold_db as f32);
        let linear_until = threshold * db_to_lin(-knee_db as f32);
        Self {
            threshold,
            linear_until,
            knee: threshold - linear_until,
        }
    }

    #[inline]
    pub(super) fn apply(&self, x: f32) -> f32 {
        let magnitude = x.abs();
        if magnitude <= self.linear_until {
            return x;
        }
        let shaped = if self.knee <= f32::EPSILON {
            self.threshold
        } else {
            self.linear_until + self.knee * ((magnitude - self.linear_until) / self.knee).tanh()
        };
        shaped.copysign(x)
    }
}

fn factor_of(choice: usize) -> Factor {
    match choice {
        0 => Factor::One,
        1 => Factor::Two,
        _ => Factor::Four,
    }
}

pub(super) struct SoftClipper {
    input: SmoothedParam,
    output: SmoothedParam,
    threshold_db: f64,
    knee_db: f64,
    curve: Curve,
    factor: Factor,
    oversamplers: [Oversampler; CHANNELS],
}

impl SoftClipper {
    pub(super) fn new() -> Self {
        Self {
            input: SmoothedParam::new(db_to_lin(INPUT_DEFAULT as f32)),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            threshold_db: THRESHOLD_DEFAULT,
            knee_db: KNEE_DEFAULT,
            curve: Curve::new(THRESHOLD_DEFAULT, KNEE_DEFAULT),
            factor: factor_of(OVERSAMPLING_DEFAULT),
            oversamplers: [Oversampler::new(); CHANNELS],
        }
    }
}

impl Effect for SoftClipper {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for gain in [&mut self.input, &mut self.output] {
            gain.set_rate(sample_rate);
            gain.snap();
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.oversamplers.iter_mut().for_each(Oversampler::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        match id {
            INPUT => self
                .input
                .set(db_to_lin(value.clamp(INPUT_RANGE.0, INPUT_RANGE.1) as f32)),
            THRESHOLD => self.threshold_db = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1),
            KNEE => self.knee_db = value.clamp(KNEE_RANGE.0, KNEE_RANGE.1),
            OVERSAMPLING => {
                let last = (OVERSAMPLING_LABELS.len() - 1) as f64;
                let factor = factor_of(value.round().clamp(0.0, last) as usize);
                if factor != self.factor {
                    self.factor = factor;
                    self.reset();
                }
            }
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            _ => {}
        }
        self.curve = Curve::new(self.threshold_db, self.knee_db);
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let curve = self.curve;
        let factor = self.factor;
        let frames = inputs[0].len();
        for ((input, output), oversampler) in
            inputs.into_iter().zip(outputs).zip(&mut self.oversamplers)
        {
            for (frame, (x, y)) in input.iter().zip(output.iter_mut()).enumerate() {
                let driven = x * self.input.peek(frame);
                let clipped = oversampler
                    .process(factor, driven, |sample| curve.apply(sample))
                    .clamp(-curve.threshold, curve.threshold);
                *y = clipped * self.output.peek(frame);
            }
        }
        self.input.advance(frames);
        self.output.advance(frames);
    }

    fn latency(&self) -> u32 {
        self.factor.latency() as u32
    }
}
