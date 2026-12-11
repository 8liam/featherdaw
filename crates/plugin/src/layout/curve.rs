//! The ADSR picture.

use super::config::{SEGMENT_BEND, SEGMENT_POINTS, SUSTAIN_WIDTH, TIME_EXPONENT};
use super::types::CurvePoints;

/// An ADSR shape from times in any one unit and a sustain level 0 to 1. Long
/// times are compressed so a short attack stays visible next to a long
/// release; decay and release bend like the exponential envelopes they show.
pub fn envelope_curve(attack: f64, decay: f64, sustain: f64, release: f64) -> CurvePoints {
    let scale = |time: f64| time.max(0.0).powf(TIME_EXPONENT);
    let (attack, decay, release) = (scale(attack), scale(decay), scale(release));
    let total = attack + decay + release;
    let sustain = sustain.clamp(0.0, 1.0);
    let spare = 1.0 - SUSTAIN_WIDTH;
    let width = |time: f64| {
        if total > 0.0 {
            time / total * spare
        } else {
            spare / 3.0
        }
    };
    let attack_end = width(attack);
    let decay_end = attack_end + width(decay);
    let release_start = decay_end + SUSTAIN_WIDTH;
    let mut points = vec![[0.0, 0.0], [attack_end as f32, 1.0]];
    bend(&mut points, attack_end, decay_end, 1.0, sustain);
    points.push([release_start as f32, sustain as f32]);
    bend(&mut points, release_start, 1.0, sustain, 0.0);
    points
}

/// Appends an exponential-looking fall from `(x0, from)` to `(x1, to)`.
fn bend(points: &mut CurvePoints, x0: f64, x1: f64, from: f64, to: f64) {
    let floor = (-SEGMENT_BEND).exp();
    for step in 1..=SEGMENT_POINTS {
        let t = step as f64 / SEGMENT_POINTS as f64;
        let fall = (1.0 - (-SEGMENT_BEND * t).exp()) / (1.0 - floor);
        let x = x0 + (x1 - x0) * t;
        points.push([x as f32, (from + (to - from) * fall) as f32]);
    }
}
