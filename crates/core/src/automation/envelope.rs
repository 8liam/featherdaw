//! Envelope evaluation. Pure and allocation free, so the audio thread can use it.

use std::f64::consts::PI;

use super::types::{AutomationPoint, CurveShape};
use crate::config::{
    AUTOMATION_EDGE_EPSILON, AUTOMATION_STAIRS_MAX, AUTOMATION_STAIRS_MIN,
    AUTOMATION_TENSION_EXPONENT,
};

/// Fraction 0.0 to 1.0 of the way from a segment's start value to its end
/// value, at `x` (0.0 to 1.0) of the way through it.
pub fn curve(shape: CurveShape, tension: f32, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let tension = f64::from(tension.clamp(-1.0, 1.0));
    match shape {
        CurveShape::Single => bend(tension, x),
        CurveShape::Hold => 0.0,
        CurveShape::Smooth => (1.0 - (PI * x).cos()) * 0.5,
        CurveShape::Stairs => {
            let steps = stairs(tension);
            step_of(x, steps).min(steps - 1.0) / (steps - 1.0).max(1.0)
        }
        CurveShape::DoubleCurve if x < 0.5 => bend(tension, x * 2.0) * 0.5,
        CurveShape::DoubleCurve => 1.0 - bend(tension, (1.0 - x) * 2.0) * 0.5,
        CurveShape::Pulse if x >= 1.0 => 1.0,
        CurveShape::Pulse => {
            let halves = step_of(x, stairs(tension) * 2.0);
            if halves % 2.0 < 1.0 { 0.0 } else { 1.0 }
        }
    }
}

/// A single curve: `x` raised to a power set by `tension`.
fn bend(tension: f64, x: f64) -> f64 {
    x.powf(AUTOMATION_TENSION_EXPONENT.powf(tension))
}

/// Which of `steps` equal steps `x` (0.0 to 1.0) falls in, counted from 0.
fn step_of(x: f64, steps: f64) -> f64 {
    (x * steps + AUTOMATION_EDGE_EPSILON).floor()
}

/// The first jump strictly after `x` inside a segment, as a share of it:
/// the next stairs step or pulse edge. `None` for shapes that never jump
/// before their end.
pub fn next_edge(shape: CurveShape, tension: f32, x: f64) -> Option<f64> {
    let tension = f64::from(tension.clamp(-1.0, 1.0));
    let steps = match shape {
        CurveShape::Stairs => stairs(tension),
        CurveShape::Pulse => stairs(tension) * 2.0,
        CurveShape::Single | CurveShape::Hold | CurveShape::Smooth | CurveShape::DoubleCurve => {
            return None;
        }
    };
    let next = step_of(x.max(0.0), steps) + 1.0;
    (next < steps).then(|| next / steps)
}

/// The first envelope time strictly after `time` where the value may jump:
/// a step or pulse edge inside the current segment, or the next point.
/// `None` after the last point. Allocation free.
pub fn next_change(points: &[AutomationPoint], time: f64) -> Option<f64> {
    let next = points.partition_point(|point| point.time.0 as f64 <= time);
    let to = points.get(next)?;
    let Some(from) = next.checked_sub(1).map(|at| points[at]) else {
        return Some(to.time.0 as f64);
    };
    let start = from.time.0 as f64;
    let span = to.time.0 as f64 - start;
    let inner = next_edge(from.shape, from.tension, (time - start) / span)
        .map(|share| start + share * span);
    Some(inner.unwrap_or(to.time.0 as f64))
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
