//! Pure, allocation-free controller math the audio thread uses.

use std::f64::consts::TAU;

use crate::automation::{CurveShape, curve};

use super::types::{LfoShape, TargetLink};

/// LFO value, -1.0 to 1.0, at `phase` cycles. Only the fraction counts.
pub fn lfo_wave(shape: LfoShape, phase: f64) -> f32 {
    let x = phase.rem_euclid(1.0);
    let value = match shape {
        LfoShape::Sine => (x * TAU).sin(),
        LfoShape::Triangle => 1.0 - 4.0 * (x - 0.5).abs(),
        LfoShape::Saw => 2.0 * x - 1.0,
        LfoShape::Square => {
            if x < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    };
    value as f32
}

/// The knob position a link sets for a controller output, both 0.0 to 1.0:
/// from `min` to `max` along a curve bent by `bend`.
pub fn link_knob(min: f32, max: f32, bend: f32, output: f32) -> f64 {
    let shaped = curve(CurveShape::Single, bend, f64::from(output.clamp(0.0, 1.0)));
    let min = f64::from(min);
    (min + (f64::from(max) - min) * shaped).clamp(0.0, 1.0)
}

impl TargetLink {
    /// The knob position this link sets for an output, 0.0 to 1.0.
    pub fn knob(&self, output: f32) -> f64 {
        link_knob(self.min, self.max, self.curve, output)
    }
}
