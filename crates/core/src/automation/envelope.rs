//! Envelope evaluation. Pure and allocation free, so the audio thread can use it.

use std::f64::consts::PI;

use super::types::{AutomationPoint, CurveShape};
use crate::config::{AUTOMATION_STAIRS_MAX, AUTOMATION_STAIRS_MIN, AUTOMATION_TENSION_EXPONENT};

/// Fraction 0.0 to 1.0 of the way from a segment's start value to its end
/// value, at `x` (0.0 to 1.0) of the way through it.
pub fn curve(shape: CurveShape, tension: f32, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let tension = f64::from(tension.clamp(-1.0, 1.0));
    match shape {
        CurveShape::Single => x.powf(AUTOMATION_TENSION_EXPONENT.powf(tension)),
        CurveShape::Hold => 0.0,
        CurveShape::Smooth => (1.0 - (PI * x).cos()) * 0.5,
        CurveShape::Stairs => {
            let steps = stairs(tension);
            (x * steps).floor().min(steps - 1.0) / (steps - 1.0).max(1.0)
        }
    }
}

/// A peak controller's knob position, 0.0 to 1.0: `base` plus `volume`
/// times the follower `level` (0.0 to 1.0) bent by `tension` like a single
/// curve segment. Allocation free.
pub fn peak_output(base: f32, volume: f32, tension: f32, level: f32) -> f32 {
    let shaped = curve(
        CurveShape::Single,
        tension,
        f64::from(level.clamp(0.0, 1.0)),
    ) as f32;
    (base + volume * shaped).clamp(0.0, 1.0)
}

/// Number of steps a stairs segment takes at a tension.
fn stairs(tension: f64) -> f64 {
    let span = f64::from(AUTOMATION_STAIRS_MAX - AUTOMATION_STAIRS_MIN);
    (f64::from(AUTOMATION_STAIRS_MIN) + (tension + 1.0) * 0.5 * span).round()
}

/// Envelope value at `time` ticks from its start. Before the first point it
/// reads the first value, after the last point the last value. `None` when
/// there are no points.
pub fn value_at(points: &[AutomationPoint], time: f64) -> Option<f32> {
    let first = points.first()?;
    let next = points.partition_point(|point| point.time.0 as f64 <= time);
    if next == 0 {
        return Some(first.value);
    }
    let from = points[next - 1];
    let Some(to) = points.get(next) else {
        return Some(from.value);
    };
    let span = to.time.0.saturating_sub(from.time.0) as f64;
    if span <= 0.0 {
        return Some(to.value);
    }
    let x = (time - from.time.0 as f64) / span;
    let amount = curve(from.shape, from.tension, x);
    let value = f64::from(from.value) + (f64::from(to.value) - f64::from(from.value)) * amount;
    Some(value.clamp(0.0, 1.0) as f32)
}

/// The tick of the last point, or zero.
pub fn envelope_length(points: &[AutomationPoint]) -> u64 {
    points.last().map_or(0, |point| point.time.0)
}
