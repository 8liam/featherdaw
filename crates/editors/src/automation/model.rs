//! Pure envelope edits and geometry, kept apart from the view so they can be
//! tested without a window.

use std::collections::BTreeSet;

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

/// The selected points moved by `dt` ticks and `dv`, from where they were
/// in `origin`. They keep their order: time moves stop at the nearest
/// unselected neighbors, and the first point stays at the envelope start.
/// Values clamp one by one.
pub(super) fn move_selection(
    origin: &[AutomationPoint],
    selected: &BTreeSet<usize>,
    dt: i64,
    dv: f32,
) -> Vec<AutomationPoint> {
    let time = |index: usize| origin.get(index).map(|point| point.time.0 as i64);
    let chosen: Vec<usize> = selected
        .iter()
        .copied()
        .take_while(|index| *index < origin.len())
        .collect();
    let mut low = i64::MIN;
    let mut high = i64::MAX;
    // Points next to each other share the unselected neighbors on both sides.
    for run in chosen.chunk_by(|a, b| a + 1 == *b) {
        let before = run.first().and_then(|first| first.checked_sub(1));
        let floor = before.and_then(time).unwrap_or(0);
        let after = run.last().and_then(|last| time(last + 1));
        let ceiling = after.unwrap_or(i64::MAX);
        for &index in run {
            let Some(time) = time(index) else {
                continue;
            };
            let (floor, ceiling) = if index == 0 {
                (time, time)
            } else {
                (floor, ceiling)
            };
            low = low.max(floor - time);
            high = high.min(ceiling.saturating_sub(time));
        }
    }
    let dt = if low > high { 0 } else { dt.clamp(low, high) };
    let mut points = origin.to_vec();
    for &index in selected {
        if let Some(point) = points.get_mut(index) {
            point.time = Tick((point.time.0 as i64 + dt).max(0) as u64);
            point.value = (point.value + dv).clamp(0.0, 1.0);
        }
    }
    points
}

/// The selected values scaled by `factor` around their middle, as FL's
/// Alt-drag on a selection.
pub(super) fn scale_selection(
    origin: &[AutomationPoint],
    selected: &BTreeSet<usize>,
    factor: f32,
) -> Vec<AutomationPoint> {
    let values = selected
        .iter()
        .filter_map(|index| origin.get(*index))
        .map(|point| point.value);
    let (low, high) = values.fold((1.0_f32, 0.0_f32), |(low, high), value| {
        (low.min(value), high.max(value))
    });
    let pivot = (low + high) * 0.5;
    let mut points = origin.to_vec();
    for &index in selected {
        if let Some(point) = points.get_mut(index) {
            point.value = (pivot + (point.value - pivot) * factor.max(0.0)).clamp(0.0, 1.0);
        }
    }
    points
}

/// The points inside the box between two canvas positions.
pub(super) fn in_box(
    points: &[AutomationPoint],
    frame: Frame,
    a: (f32, f32),
    b: (f32, f32),
) -> BTreeSet<usize> {
    let (left, right) = (a.0.min(b.0), a.0.max(b.0));
    let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
    points
        .iter()
        .enumerate()
        .filter(|(_, point)| {
            let (x, y) = (frame.x(point.time.0 as f64), frame.y(point.value));
            (left..=right).contains(&x) && (top..=bottom).contains(&y)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Deletes the selected points unless that would delete them all. False
/// when nothing went.
pub(super) fn remove_selection(
    points: &mut Vec<AutomationPoint>,
    selected: &BTreeSet<usize>,
) -> bool {
    let doomed = selected
        .iter()
        .filter(|index| **index < points.len())
        .count();
    if doomed == 0 || doomed >= points.len() {
        return false;
    }
    let mut index = 0;
    points.retain(|_| {
        let keep = !selected.contains(&index);
        index += 1;
        keep
    });
    if let Some(first) = points.first_mut() {
        first.time = Tick::ZERO;
    }
    true
}

/// The selected points with times from the first of them, for pasting.
pub(super) fn copy_selection(
    points: &[AutomationPoint],
    selected: &BTreeSet<usize>,
) -> Vec<AutomationPoint> {
    let chosen: Vec<AutomationPoint> = selected
        .iter()
        .filter_map(|index| points.get(*index).copied())
        .collect();
    let start = chosen.first().map_or(0, |point| point.time.0);
    chosen
        .into_iter()
        .map(|point| AutomationPoint {
            time: Tick(point.time.0 - start),
            ..point
        })
        .collect()
}

/// `points` with `clip` pasted at `at`, replacing the points it covers,
/// and the indices of the pasted points.
pub(super) fn paste(
    points: &[AutomationPoint],
    clip: &[AutomationPoint],
    at: Tick,
) -> (Vec<AutomationPoint>, BTreeSet<usize>) {
    let span = envelope_length(clip);
    let end = Tick(at.0.saturating_add(span));
    let mut merged: Vec<AutomationPoint> = points
        .iter()
        .filter(|point| point.time < at || point.time > end)
        .copied()
        .collect();
    let insert = merged.partition_point(|point| point.time < at);
    let pasted = clip.iter().map(|point| AutomationPoint {
        time: Tick(at.0.saturating_add(point.time.0)),
        ..*point
    });
    merged.splice(insert..insert, pasted);
    (merged, (insert..insert + clip.len()).collect())
}

/// The stretch an LFO fill covers: from the first to the last selected
/// point, or the whole envelope when fewer than two are selected.
pub(super) fn fill_range(
    points: &[AutomationPoint],
    selected: &BTreeSet<usize>,
    min: u64,
) -> (Tick, Tick) {
    let times: Vec<Tick> = selected
        .iter()
        .filter_map(|index| points.get(*index))
        .map(|point| point.time)
        .collect();
    match (times.first(), times.last()) {
        (Some(first), Some(last)) if times.len() >= 2 && last > first => (*first, *last),
        _ => (Tick::ZERO, Tick(envelope_length(points).max(min))),
    }
}

/// The middle value of the points from `start` to `end`, where an LFO fill
/// swings.
pub(super) fn middle_value(points: &[AutomationPoint], start: Tick, end: Tick) -> f32 {
    let inside: Vec<f32> = points
        .iter()
        .filter(|point| point.time >= start && point.time <= end)
        .map(|point| point.value)
        .collect();
    if inside.is_empty() {
        return value_at(points, start.0 as f64).unwrap_or(0.5);
    }
    inside.iter().sum::<f32>() / inside.len() as f32
}

/// An envelope as long as `points` held flat at `value`, as FL's "init
/// from current value".
pub(super) fn flat_at(points: &[AutomationPoint], value: f32, min: u64) -> Vec<AutomationPoint> {
    let point = |time| AutomationPoint {
        time,
        value: value.clamp(0.0, 1.0),
        shape: CurveShape::Single,
        tension: 0.0,
    };
    vec![
        point(Tick::ZERO),
        point(Tick(envelope_length(points).max(min))),
    ]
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
        let moved = move_selection(&points, &BTreeSet::from([1]), 500, -0.8);
        assert_eq!(moved[1].time, Tick(96));
        assert!((moved[1].value - 0.2).abs() < 1e-6);
        let first = move_selection(&points, &BTreeSet::from([0]), 40, 0.4);
        assert_eq!(first[0].time, Tick::ZERO);
        assert!(remove_selection(&mut points, &BTreeSet::from([0])));
        assert_eq!(points[0].time, Tick::ZERO);
        assert!(remove_selection(&mut points, &BTreeSet::from([0])));
        assert!(!remove_selection(&mut points, &BTreeSet::from([0])));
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

    fn ramp() -> Vec<AutomationPoint> {
        [0, 48, 96, 144]
            .into_iter()
            .zip([0.0, 0.25, 0.5, 1.0])
            .map(|(time, value)| AutomationPoint {
                time: Tick(time),
                value,
                shape: CurveShape::Single,
                tension: 0.0,
            })
            .collect()
    }

    fn set(indices: &[usize]) -> BTreeSet<usize> {
        indices.iter().copied().collect()
    }

    #[test]
    fn selections_move_between_their_neighbors() {
        let points = ramp();
        let moved = move_selection(&points, &set(&[1, 2]), 100, 0.6);
        // The run stops one neighbor short: 96 can reach 144, so 48 reaches 96.
        assert_eq!(moved[1].time, Tick(96));
        assert_eq!(moved[2].time, Tick(144));
        assert_eq!((moved[1].value, moved[2].value), (0.85, 1.0));
        let pinned = move_selection(&points, &set(&[0, 1]), 30, 0.0);
        assert_eq!(pinned[1].time, Tick(48), "the first point holds the start");
        let back = move_selection(&points, &set(&[3]), -500, 0.0);
        assert_eq!(back[3].time, Tick(96));
    }

    #[test]
    fn scaling_spreads_values_around_their_middle() {
        let scaled = scale_selection(&ramp(), &set(&[1, 2]), 2.0);
        assert_eq!((scaled[1].value, scaled[2].value), (0.125, 0.625));
        assert_eq!(scaled[0].value, 0.0);
        let flat = scale_selection(&ramp(), &set(&[1, 2]), 0.0);
        assert_eq!(flat[1].value, flat[2].value);
    }

    #[test]
    fn boxes_select_and_selections_delete_copy_and_paste() {
        let points = ramp();
        let frame = Frame {
            span: 192.0,
            width: 192.0,
            height: 100.0,
        };
        assert_eq!(
            in_box(&points, frame, (40.0, 0.0), (100.0, 100.0)),
            set(&[1, 2])
        );
        let mut gone = points.clone();
        assert!(remove_selection(&mut gone, &set(&[0, 1])));
        assert_eq!(gone.len(), 2);
        assert_eq!(gone[0].time, Tick::ZERO);
        let mut all = points.clone();
        assert!(!remove_selection(&mut all, &set(&[0, 1, 2, 3])));
        assert_eq!(all, points);
        let clip = copy_selection(&points, &set(&[1, 2]));
        assert_eq!(clip[0].time, Tick::ZERO);
        assert_eq!(clip[1].time, Tick(48));
        let (pasted, indices) = paste(&points, &clip, Tick(120));
        let times: Vec<u64> = pasted.iter().map(|point| point.time.0).collect();
        assert_eq!(times, [0, 48, 96, 120, 168]);
        assert_eq!(indices, set(&[3, 4]));
    }

    #[test]
    fn fills_cover_the_selection_or_the_whole_envelope() {
        let points = ramp();
        assert_eq!(
            fill_range(&points, &set(&[1, 3]), 384),
            (Tick(48), Tick(144))
        );
        assert_eq!(fill_range(&points, &set(&[1]), 384), (Tick(0), Tick(384)));
        assert_eq!(middle_value(&points, Tick(48), Tick(96)), 0.375);
        let flat = flat_at(&points, 0.3, 0);
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[1].time, Tick(144));
        assert!(flat.iter().all(|point| point.value == 0.3));
    }

    /// The move limits, looking for the neighbors of each point on its own.
    fn move_one_by_one(
        origin: &[AutomationPoint],
        selected: &BTreeSet<usize>,
        dt: i64,
    ) -> Vec<Tick> {
        let mut low = i64::MIN;
        let mut high = i64::MAX;
        for &index in selected {
            let time = origin[index].time.0 as i64;
            let before = (0..index).rev().find(|at| !selected.contains(at));
            let after = (index + 1..origin.len()).find(|at| !selected.contains(at));
            if index == 0 {
                (low, high) = (low.max(0), high.min(0));
            } else {
                low = low.max(before.map_or(0, |at| origin[at].time.0 as i64) - time);
                high = high.min(after.map_or(i64::MAX, |at| origin[at].time.0 as i64) - time);
            }
        }
        let dt = if low > high { 0 } else { dt.clamp(low, high) };
        let mut times: Vec<Tick> = origin.iter().map(|point| point.time).collect();
        for &index in selected {
            times[index] = Tick((times[index].0 as i64 + dt).max(0) as u64);
        }
        times
    }

    /// `count` points at uneven distances.
    fn uneven(count: u64) -> Vec<AutomationPoint> {
        (0..count)
            .map(|index| AutomationPoint {
                time: Tick(index * 40 + index * index % 17),
                value: 0.5,
                shape: CurveShape::Single,
                tension: 0.0,
            })
            .collect()
    }

    #[test]
    fn any_selection_stops_at_its_unselected_neighbors() {
        let points = uneven(10);
        for bits in 0..1_usize << points.len() {
            let selected = (0..points.len()).filter(|at| bits >> at & 1 == 1).collect();
            for dt in [-1_000, -13, 0, 13, 1_000] {
                let moved: Vec<Tick> = move_selection(&points, &selected, dt, 0.0)
                    .iter()
                    .map(|point| point.time)
                    .collect();
                let expected = move_one_by_one(&points, &selected, dt);
                assert_eq!(moved, expected, "{selected:?} by {dt}");
            }
        }
    }

    /// Prints how long one pointer move takes with every point selected.
    #[test]
    #[ignore = "prints timings"]
    fn move_timing() {
        for count in [100, 500, 2_000] {
            let points = uneven(count);
            let selected = (0..points.len()).collect();
            for _ in 0..3 {
                let started = std::time::Instant::now();
                std::hint::black_box(move_one_by_one(&points, &selected, 5));
                let before = started.elapsed().as_secs_f64() * 1e3;
                let started = std::time::Instant::now();
                std::hint::black_box(move_selection(&points, &selected, 5, 0.0));
                let after = started.elapsed().as_secs_f64() * 1e3;
                println!("{count} points: one by one {before:.3} ms, by run {after:.4} ms");
            }
        }
    }
}
