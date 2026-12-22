//! Edits the editor makes to a curve. They return new points, which are
//! always a valid curve.

use super::config::{MAX_POINTS, MIN_POINTS};
use super::curve::CurvePoint;

/// `value` on the nearest of `divisions` equal steps, or as it is with none.
pub fn snap(value: f32, divisions: Option<u32>) -> f32 {
    let value = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match divisions {
        Some(divisions) if divisions > 0 => (value * divisions as f32).round() / divisions as f32,
        _ => value,
    }
}

/// `points` with point `index` at `[x, y]`. It stays between its neighbours,
/// and the first and last points keep their `x`, so the curve always spans
/// the cycle.
pub fn move_point(points: &[CurvePoint], index: usize, [x, y]: [f32; 2]) -> Vec<CurvePoint> {
    let mut points = points.to_vec();
    let last = points.len().saturating_sub(1);
    if index > last || points.is_empty() {
        return points;
    }
    let x = if index == 0 || index == last {
        points[index][0]
    } else {
        snap(x, None).clamp(points[index - 1][0], points[index + 1][0])
    };
    points[index] = [x, snap(y, None), points[index][2]];
    points
}

/// `points` with a new one at `[x, y]` and its index, or `None` when the
/// curve is full. Both halves of a split segment keep its tension.
pub fn add_point(points: &[CurvePoint], [x, y]: [f32; 2]) -> Option<(Vec<CurvePoint>, usize)> {
    if points.len() >= MAX_POINTS {
        return None;
    }
    let (x, y) = (snap(x, None), snap(y, None));
    // Never outside the ends, which hold the cycle's edges.
    let index = points
        .partition_point(|point| point[0] <= x)
        .clamp(1, points.len().saturating_sub(1).max(1));
    let tension = points.get(index).map_or(0.0, |point| point[2]);
    let mut points = points.to_vec();
    points.insert(index, [x, y, tension]);
    Some((points, index))
}

/// `points` without point `index`. The ends stay, and so do the last two.
pub fn remove_point(points: &[CurvePoint], index: usize) -> Vec<CurvePoint> {
    let mut points = points.to_vec();
    if index > 0 && index + 1 < points.len() && points.len() > MIN_POINTS {
        points.remove(index);
    }
    points
}

/// `points` with the segment that ends at `index` bent to `tension`.
pub fn bend_segment(points: &[CurvePoint], index: usize, tension: f32) -> Vec<CurvePoint> {
    let mut points = points.to_vec();
    if index > 0
        && tension.is_finite()
        && let Some(point) = points.get_mut(index)
    {
        point[2] = tension.clamp(-1.0, 1.0);
    }
    points
}
