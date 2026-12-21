//! The LFO shapes and what they do to the gain, shared by the processor and
//! the editor's picture.

use std::f64::consts::{FRAC_PI_4, SQRT_2, TAU};

use super::config::*;

/// A triangle that starts at 0, peaks at a quarter and dips at three
/// quarters.
fn triangle(phase: f64) -> f64 {
    let phase = phase.rem_euclid(1.0);
    if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    }
}

/// The value of a periodic `shape` at `phase` (0 to 1), -1 to 1. The square
/// is high for the first half; `smooth` (0 to 1) turns its edges into
/// ramps up to `SQUARE_EDGE` of the cycle long. Sample-and-hold is not
/// periodic and reads 0 here.
pub(super) fn wave(shape: usize, phase: f64, smooth: f64) -> f64 {
    match shape {
        SHAPE_SINE => (TAU * phase).sin(),
        SHAPE_TRIANGLE => triangle(phase),
        SHAPE_SQUARE => {
            let edge = smooth.clamp(0.0, 1.0) * SQUARE_EDGE;
            if edge > 0.0 {
                (triangle(phase) / (2.0 * edge)).clamp(-1.0, 1.0)
            } else if phase.rem_euclid(1.0) < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => 0.0,
    }
}

/// Tremolo gain for an LFO value `lfo` (-1 to 1): full at the top, down by
/// `depth` at the bottom.
pub(super) fn tremolo_gain(lfo: f64, depth: f64) -> f64 {
    1.0 - depth * 0.5 * (1.0 - lfo)
}

/// Left and right gains of a constant-power pan to `depth * lfo` (-1 left,
/// 1 right). The centre is unity on both sides.
pub(super) fn pan_gains(lfo: f64, depth: f64) -> [f64; 2] {
    let position = (depth * lfo).clamp(-1.0, 1.0);
    let angle = (position + 1.0) * FRAC_PI_4;
    [angle.cos() * SQRT_2, angle.sin() * SQRT_2]
}
