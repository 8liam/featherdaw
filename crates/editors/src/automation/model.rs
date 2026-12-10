//! Pure envelope edits and geometry, kept apart from the view so they can be
//! tested without a window.

use studio_core::time::ticks_per_signature_beat;
use studio_core::{AutomationPoint, CurveShape, Tick, TimeSignature, envelope_length, value_at};

use crate::shared::snap::{LineKind, grid_spacing, line_kind};

/// Maps between ticks and values and a canvas of `width` by `height` pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub(super) span: f64,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl Frame {
    pub(super) fn x(self, tick: f64) -> f32 {
        if self.span <= 0.0 {
            return 0.0;
        }
        (tick / self.span * f64::from(self.width)) as f32
    }

    pub(super) fn y(self, value: f32) -> f32 {
        (1.0 - value.clamp(0.0, 1.0)) * self.height
    }

    pub(super) fn tick(self, x: f32) -> f64 {
        if self.width <= 0.0 {
            return 0.0;
        }
        (f64::from(x.clamp(0.0, self.width)) / f64::from(self.width)) * self.span
    }

    pub(super) fn value(self, y: f32) -> f32 {
        if self.height <= 0.0 {
            return 0.0;
        }
        (1.0 - y / self.height).clamp(0.0, 1.0)
    }
}

/// Grid lines inside the frame after its start, at least one beat of the
/// signature apart, with how strongly each is drawn.
pub(super) fn grid_lines(
    frame: Frame,
    signature: TimeSignature,
) -> impl Iterator<Item = (u64, LineKind)> {
    let scale = if frame.span > 0.0 {
        f64::from(frame.width) / frame.span
    } else {
        0.0
    };
    let spacing = if scale > 0.0 {
        grid_spacing(scale, signature).max(ticks_per_signature_beat(signature).0)
    } else {
        u64::MAX
    };
    let last = frame.span.max(0.0) as u64;
    (1..)
        .map(move |index: u64| index.saturating_mul(spacing))
        .take_while(move |tick| *tick <= last)
        .map(move |tick| (tick, line_kind(tick, signature)))
}

/// Ticks shown for these points: past the last point, at least `min`.
pub(super) fn span_for(points: &[AutomationPoint], min: u64, tail: f64) -> f64 {
    let last = envelope_length(points) as f64;
    (last * (1.0 + tail)).max(min as f64)
}

/// The point within `radius` pixels of (`x`, `y`), nearest first.
pub(super) fn hit_point(
    points: &[AutomationPoint],
    frame: Frame,
    x: f32,
    y: f32,
    radius: f32,
) -> Option<usize> {
    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let dx = frame.x(point.time.0 as f64) - x;
            let dy = frame.y(point.value) - y;
            (index, dx * dx + dy * dy)
        })
        .filter(|(_, distance)| *distance <= radius * radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// Where the tension handle of the segment after point `index` sits.
pub(super) fn handle(points: &[AutomationPoint], index: usize, frame: Frame) -> Option<(f32, f32)> {
    let from = points.get(index)?;
    let to = points.get(index + 1)?;
    let middle = (from.time.0 as f64 + to.time.0 as f64) * 0.5;
    let value = value_at(points, middle)?;
    Some((frame.x(middle), frame.y(value)))
}

/// The segment whose tension handle is within `radius` of (`x`, `y`).
pub(super) fn hit_handle(
    points: &[AutomationPoint],
    frame: Frame,
    x: f32,
    y: f32,
    radius: f32,
) -> Option<usize> {
    (0..points.len().saturating_sub(1)).find(|index| {
        handle(points, *index, frame).is_some_and(|(hx, hy)| {
            let (dx, dy) = (hx - x, hy - y);
            dx * dx + dy * dy <= radius * radius
        })
    })
}

/// Adds a point and returns its index. It takes the shape of the segment it
/// splits.
pub(super) fn insert(points: &mut Vec<AutomationPoint>, time: Tick, value: f32) -> usize {
    let index = points.partition_point(|point| point.time <= time);
    let (shape, tension) = index
        .checked_sub(1)
        .and_then(|before| points.get(before))
        .map_or((CurveShape::Single, 0.0), |point| {
            (point.shape, point.tension)
        });
    points.insert(
        index,
        AutomationPoint {
            time,
            value: value.clamp(0.0, 1.0),
            shape,
            tension,
        },
    );
    index
}

/// Moves a point, kept between its neighbors. The first point stays at the
/// envelope start.
pub(super) fn move_point(points: &mut [AutomationPoint], index: usize, time: Tick, value: f32) {
    let low = match index {
        0 => Tick::ZERO,
        _ => points[index - 1].time,
    };
    let high = points
        .get(index + 1)
        .map_or(Tick(u64::MAX), |point| point.time);
    if let Some(point) = points.get_mut(index) {
        point.time = if index == 0 {
            Tick::ZERO
        } else {
            Tick(time.0.clamp(low.0, high.0))
        };
        point.value = value.clamp(0.0, 1.0);
    }
}

/// Deletes a point unless it is the only one.
pub(super) fn remove(points: &mut Vec<AutomationPoint>, index: usize) -> bool {
    if points.len() <= 1 || index >= points.len() {
        return false;
    }
    points.remove(index);
    if let Some(first) = points.first_mut() {
        first.time = Tick::ZERO;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Vec<AutomationPoint> {
        studio_core::Automation::flat(
            studio_core::AutomationId(1),
            "Test",
            studio_core::AutomationTarget::Tempo,
            0.5,
            Tick(96),
        )
        .points
    }

    const FRAME: Frame = Frame {
        span: 192.0,
        width: 192.0,
        height: 100.0,
    };

    #[test]
    fn points_are_added_moved_between_neighbors_and_removed() {
        let mut points = flat();
        let index = insert(&mut points, Tick(48), 1.0);
        assert_eq!(index, 1);
        assert_eq!(points.len(), 3);
        move_point(&mut points, 1, Tick(500), 0.2);
        assert_eq!(points[1].time, Tick(96));
        assert_eq!(points[1].value, 0.2);
        move_point(&mut points, 0, Tick(40), 0.9);
        assert_eq!(points[0].time, Tick::ZERO);
        assert!(remove(&mut points, 0));
        assert_eq!(points[0].time, Tick::ZERO);
        assert!(remove(&mut points, 0));
        assert!(!remove(&mut points, 0));
    }

    #[test]
    fn hits_find_points_and_handles() {
        let mut points = flat();
        points[1].value = 1.0;
        assert_eq!(hit_point(&points, FRAME, 1.0, 50.0, 4.0), Some(0));
        assert_eq!(hit_point(&points, FRAME, 96.0, 1.0, 4.0), Some(1));
        assert_eq!(hit_point(&points, FRAME, 40.0, 40.0, 4.0), None);
        // Halfway along the line from 0.5 to 1.0.
        assert_eq!(hit_handle(&points, FRAME, 48.0, 25.0, 4.0), Some(0));
        assert_eq!(FRAME.value(FRAME.y(0.3)), 0.3);
        assert_eq!(FRAME.tick(f64::from(FRAME.x(60.0)) as f32), 60.0);
    }

    #[test]
    fn grid_lines_mark_bars_and_beats_of_the_signature() {
        // Two bars of 3/4 or 6/8 across 576 px, one pixel per tick.
        let frame = Frame {
            span: 576.0,
            width: 576.0,
            height: 100.0,
        };
        let lines = |numerator, denominator| {
            let signature = TimeSignature {
                numerator,
                denominator,
            };
            grid_lines(frame, signature).collect::<Vec<_>>()
        };
        let three_four = lines(3, 4);
        assert_eq!(three_four.len(), 6);
        assert_eq!(three_four[1], (192, LineKind::Beat));
        assert_eq!(three_four[2], (288, LineKind::Bar));
        let six_eight = lines(6, 8);
        assert_eq!(six_eight.len(), 12);
        assert_eq!(six_eight[0], (48, LineKind::Beat));
        assert_eq!(six_eight[5], (288, LineKind::Bar));
        assert_eq!(six_eight[11], (576, LineKind::Bar));
    }
}
