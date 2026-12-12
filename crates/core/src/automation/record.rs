//! Turning recorded control moves into envelope points.

use super::envelope::value_at;
use super::types::{AutomationPoint, CurveShape};
use crate::time::Tick;

/// One recorded control position: when, and its envelope value (0.0 to 1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordedPoint {
    /// Position on the envelope.
    pub time: Tick,
    /// Envelope value, 0.0 to 1.0.
    pub value: f32,
}

/// Splits a recording into passes: a new pass starts each time the time
/// goes backwards, as when a loop wraps.
pub fn split_passes(points: &[RecordedPoint]) -> Vec<&[RecordedPoint]> {
    let mut passes = Vec::new();
    let mut start = 0;
    for index in 1..points.len() {
        if points[index].time < points[index - 1].time {
            passes.push(&points[start..index]);
            start = index;
        }
    }
    if start < points.len() {
        passes.push(&points[start..]);
    }
    passes
}

/// Drops recorded points the curve does not need. Points at the same tick
/// keep the last value, points closer than `min_spacing` to the previous
/// kept point are dropped, and the rest are simplified so no dropped point
/// is more than `tolerance` from the straight line between kept ones. The
/// first and last points are always kept.
pub fn thin_points(
    points: &[RecordedPoint],
    tolerance: f32,
    min_spacing: Tick,
) -> Vec<RecordedPoint> {
    let mut spaced: Vec<RecordedPoint> = Vec::with_capacity(points.len());
    for (index, &point) in points.iter().enumerate() {
        let last = index + 1 == points.len();
        match spaced.last_mut() {
            Some(previous) if previous.time == point.time => previous.value = point.value,
            Some(previous)
                if !last && point.time.0.saturating_sub(previous.time.0) < min_spacing.0 => {}
            _ => spaced.push(point),
        }
    }
    if spaced.len() <= 2 {
        return spaced;
    }
    let mut keep = vec![false; spaced.len()];
    keep[0] = true;
    keep[spaced.len() - 1] = true;
    let mut stack = vec![(0, spaced.len() - 1)];
    while let Some((from, to)) = stack.pop() {
        if to <= from + 1 {
            continue;
        }
        let (a, b) = (spaced[from], spaced[to]);
        let span = (b.time.0 - a.time.0) as f64;
        let mut worst = (0.0_f64, from);
        for (index, point) in spaced.iter().enumerate().take(to).skip(from + 1) {
            let x = (point.time.0 - a.time.0) as f64 / span;
            let line = f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * x;
            let error = (f64::from(point.value) - line).abs();
            if error > worst.0 {
                worst = (error, index);
            }
        }
        if worst.0 > f64::from(tolerance) {
            keep[worst.1] = true;
            stack.push((from, worst.1));
            stack.push((worst.1, to));
        }
    }
    spaced
        .into_iter()
        .zip(keep)
        .filter_map(|(point, kept)| kept.then_some(point))
        .collect()
}

/// `existing` with the recorded range replaced by `recorded`. Points inside
/// the range go; anchors one tick outside each end keep the old curve
/// where the recording did not reach. `recorded` must be sorted by time.
pub fn overwrite_points(
    existing: &[AutomationPoint],
    recorded: &[RecordedPoint],
) -> Vec<AutomationPoint> {
    let (Some(first), Some(last)) = (recorded.first(), recorded.last()) else {
        return existing.to_vec();
    };
    let (start, end) = (first.time, last.time);
    let mut points = Vec::with_capacity(existing.len() + recorded.len() + 2);
    let before = existing.iter().filter(|point| point.time < start);
    points.extend(before.copied());
    if start.0 > 0
        && existing.iter().any(|point| point.time < start)
        && let Some(value) = value_at(existing, (start.0 - 1) as f64)
        && points.last().is_none_or(|point| point.time.0 < start.0 - 1)
    {
        points.push(flat(Tick(start.0 - 1), value));
    }
    points.extend(recorded.iter().map(|point| flat(point.time, point.value)));
    let after: Vec<_> = existing.iter().filter(|point| point.time > end).collect();
    if let Some(next) = after.first()
        && next.time.0 > end.0 + 1
        && let Some(value) = value_at(existing, (end.0 + 1) as f64)
    {
        points.push(flat(Tick(end.0 + 1), value));
    }
    points.extend(after.into_iter().copied());
    points
}

fn flat(time: Tick, value: f32) -> AutomationPoint {
    AutomationPoint {
        time,
        value: value.clamp(0.0, 1.0),
        shape: CurveShape::Single,
        tension: 0.0,
    }
}

#[cfg(test)]
mod tests;
