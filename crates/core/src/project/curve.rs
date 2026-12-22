//! Expression a note changes while it sounds: bend, pressure and timbre
//! curves, recorded from an MPE controller or drawn in the piano roll.

use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use studio_plugin::ExpressionKind;

use crate::config::{
    CURVE_HOLD_TICKS, CURVE_TOLERANCE_BEND, CURVE_TOLERANCE_UNIT, NOTE_BEND_MAX,
    NOTE_CURVE_POINTS_MAX,
};
use crate::time::Tick;

/// One point of a note curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    /// Ticks after the note start.
    pub at: Tick,
    /// Semitones for bend, 0.0 to 1.0 for pressure and timbre.
    pub value: f32,
}

/// The expression curves of one note. Values move in straight lines between
/// points, and hold before the first and after the last. An empty curve
/// sends nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteCurves {
    /// Semitones, -`NOTE_BEND_MAX` to `NOTE_BEND_MAX`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bend: Vec<CurvePoint>,
    /// 0.0 to 1.0; 0.0 is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<CurvePoint>,
    /// MPE slide (CC74), 0.0 to 1.0; 0.5 is neutral.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub timbre: Vec<CurvePoint>,
}

/// The value of `points` at `at` ticks, or `None` for an empty curve.
pub fn curve_value(points: &[CurvePoint], at: f64) -> Option<f32> {
    let next = points.partition_point(|point| point.at.0 as f64 <= at);
    let Some(before) = next.checked_sub(1).map(|index| points[index]) else {
        return points.first().map(|point| point.value);
    };
    let Some(after) = points.get(next) else {
        return Some(before.value);
    };
    let span = after.at.0.saturating_sub(before.at.0) as f64;
    let share = ((at - before.at.0 as f64) / span) as f32;
    Some(before.value + (after.value - before.value) * share)
}

impl NoteCurves {
    /// The points of one curve.
    pub fn points(&self, kind: ExpressionKind) -> &[CurvePoint] {
        match kind {
            ExpressionKind::Bend => &self.bend,
            ExpressionKind::Pressure => &self.pressure,
            ExpressionKind::Timbre => &self.timbre,
        }
    }

    /// The points of one curve, to change.
    pub fn points_mut(&mut self, kind: ExpressionKind) -> &mut Vec<CurvePoint> {
        match kind {
            ExpressionKind::Bend => &mut self.bend,
            ExpressionKind::Pressure => &mut self.pressure,
            ExpressionKind::Timbre => &mut self.timbre,
        }
    }

    /// Whether no curve has a point.
    pub fn is_empty(&self) -> bool {
        self.bend.is_empty() && self.pressure.is_empty() && self.timbre.is_empty()
    }

    /// The curves to store in a note: `None` when every one is empty.
    pub fn shared(self) -> Option<Arc<Self>> {
        (!self.is_empty()).then(|| Arc::new(self))
    }

    /// Whether every curve is in order, in range and within
    /// `NOTE_CURVE_POINTS_MAX`.
    pub fn is_valid(&self) -> bool {
        ExpressionKind::ALL.into_iter().all(|kind| {
            let points = self.points(kind);
            points.len() <= NOTE_CURVE_POINTS_MAX
                && points.windows(2).all(|pair| pair[0].at < pair[1].at)
                && points
                    .iter()
                    .all(|point| curve_range(kind).contains(&point.value))
        })
    }

    /// Curves with each kind's points replaced by `change`.
    fn map(&self, change: impl Fn(&[CurvePoint]) -> Vec<CurvePoint>) -> Option<Arc<Self>> {
        Self {
            bend: change(&self.bend),
            pressure: change(&self.pressure),
            timbre: change(&self.timbre),
        }
        .shared()
    }

    /// The part from `from` on, `length` ticks long, as a note cut out of
    /// this one plays it.
    pub fn slice(&self, from: Tick, length: Tick) -> Option<Arc<Self>> {
        let end = from.saturating_add(length);
        self.map(|points| {
            let Some(first) = curve_value(points, from.0 as f64) else {
                return Vec::new();
            };
            let edge = |at: Tick, value| CurvePoint {
                at: at.saturating_sub(from),
                value,
            };
            let mut cut = vec![edge(from, first)];
            cut.extend(
                points
                    .iter()
                    .filter(|point| point.at > from && point.at < end)
                    .map(|point| edge(point.at, point.value)),
            );
            if points.last().is_some_and(|last| last.at >= end)
                && end > from
                && let Some(last) = curve_value(points, end.0 as f64)
            {
                cut.push(edge(end, last));
            }
            cut.truncate(NOTE_CURVE_POINTS_MAX);
            cut
        })
    }

    /// The curves starting `by` ticks later.
    pub fn delayed(&self, by: Tick) -> Option<Arc<Self>> {
        self.map(|points| {
            points
                .iter()
                .map(|point| CurvePoint {
                    at: point.at.saturating_add(by),
                    ..*point
                })
                .collect()
        })
    }

    /// The curves played backwards over a note `length` ticks long.
    pub fn reversed(&self, length: Tick) -> Option<Arc<Self>> {
        self.slice(Tick::ZERO, length)?.map(|points| {
            points
                .iter()
                .rev()
                .map(|point| CurvePoint {
                    at: length.saturating_sub(point.at),
                    value: point.value,
                })
                .collect()
        })
    }

    /// These curves up to `at`, then `next` from there on, for two notes
    /// merged into one. A side without a curve rests at its neutral value.
    pub fn joined(&self, at: Tick, next: &Self) -> Option<Arc<Self>> {
        let mut joined = Self::default();
        for kind in ExpressionKind::ALL {
            let (before, after) = (self.points(kind), next.points(kind));
            if before.is_empty() && after.is_empty() {
                continue;
            }
            let neutral = [CurvePoint {
                at: Tick::ZERO,
                value: kind.neutral(),
            }];
            let or_neutral = |points: &[CurvePoint]| {
                if points.is_empty() {
                    neutral.to_vec()
                } else {
                    points.to_vec()
                }
            };
            let points = joined.points_mut(kind);
            let before = or_neutral(before);
            points.extend(before.iter().copied().filter(|point| point.at < at));
            // Hold up to the join, so the first curve does not ramp early.
            let edge = at.saturating_sub(Tick(1));
            if points.last().is_some_and(|last| last.at < edge)
                && let Some(value) = curve_value(&before, edge.0 as f64)
            {
                points.push(CurvePoint { at: edge, value });
            }
            let after = or_neutral(after);
            if let Some(value) = curve_value(&after, 0.0)
                && after[0].at > Tick::ZERO
            {
                points.push(CurvePoint { at, value });
            }
            points.extend(after.iter().map(|point| CurvePoint {
                at: at.saturating_add(point.at),
                value: point.value,
            }));
            points.truncate(NOTE_CURVE_POINTS_MAX);
        }
        joined.shared()
    }
}

/// The values a curve can hold.
pub fn curve_range(kind: ExpressionKind) -> std::ops::RangeInclusive<f32> {
    match kind {
        ExpressionKind::Bend => -NOTE_BEND_MAX..=NOTE_BEND_MAX,
        ExpressionKind::Pressure | ExpressionKind::Timbre => 0.0..=1.0,
    }
}

/// Turns recorded controller values, in time order, into a curve with few
/// points. A controller sends nothing while it rests, so a gap holds its
/// value instead of ramping across.
pub fn curve_from_samples(kind: ExpressionKind, samples: &[CurvePoint]) -> Vec<CurvePoint> {
    let range = curve_range(kind);
    let mut points: Vec<CurvePoint> = Vec::with_capacity(samples.len());
    for sample in samples {
        if !sample.value.is_finite() {
            continue;
        }
        let value = sample.value.clamp(*range.start(), *range.end());
        if let Some(last) = points.last().copied() {
            if last.at >= sample.at {
                if let Some(last) = points.last_mut() {
                    last.value = value;
                }
                continue;
            }
            if sample.at.0 - last.at.0 > CURVE_HOLD_TICKS {
                points.push(CurvePoint {
                    at: Tick(sample.at.0 - 1),
                    value: last.value,
                });
            }
        }
        points.push(CurvePoint {
            at: sample.at,
            value,
        });
    }
    let mut tolerance = match kind {
        ExpressionKind::Bend => CURVE_TOLERANCE_BEND,
        ExpressionKind::Pressure | ExpressionKind::Timbre => CURVE_TOLERANCE_UNIT,
    };
    let mut thinned = thin(&points, tolerance);
    // A tolerance as wide as the range leaves two points, so this ends.
    while thinned.len() > NOTE_CURVE_POINTS_MAX {
        tolerance *= 2.0;
        thinned = thin(&points, tolerance);
    }
    if thinned.iter().all(|point| point.value == kind.neutral()) {
        return Vec::new();
    }
    if thinned.iter().all(|point| point.value == thinned[0].value) {
        thinned.truncate(1);
    }
    thinned
}

/// Drops points a straight line passes within `tolerance` of
/// (Ramer-Douglas-Peucker, measured in value only).
fn thin(points: &[CurvePoint], tolerance: f32) -> Vec<CurvePoint> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((from, to)) = spans.pop() {
        let ends = [points[from], points[to]];
        let worst = (from + 1..to)
            .map(|index| {
                let line = curve_value(&ends, points[index].at.0 as f64).unwrap_or(0.0);
                (index, (points[index].value - line).abs())
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, error)) = worst
            && error > tolerance
        {
            keep[index] = true;
            spans.extend([(from, index), (index, to)]);
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(point, keep)| keep.then_some(*point))
        .collect()
}

pub(super) fn serialize<S: Serializer>(
    curves: &Option<Arc<NoteCurves>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    curves.as_deref().serialize(serializer)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Arc<NoteCurves>>, D::Error> {
    Ok(Option::<NoteCurves>::deserialize(deserializer)?.and_then(NoteCurves::shared))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(values: &[(u64, f32)]) -> Vec<CurvePoint> {
        values
            .iter()
            .map(|&(at, value)| CurvePoint {
                at: Tick(at),
                value,
            })
            .collect()
    }

    fn bend(values: &[(u64, f32)]) -> NoteCurves {
        NoteCurves {
            bend: points(values),
            ..NoteCurves::default()
        }
    }

    #[test]
    fn values_ramp_between_points_and_hold_outside() {
        let curve = points(&[(10, 1.0), (20, 3.0)]);
        assert_eq!(curve_value(&curve, 0.0), Some(1.0));
        assert_eq!(curve_value(&curve, 15.0), Some(2.0));
        assert_eq!(curve_value(&curve, 99.0), Some(3.0));
        assert_eq!(curve_value(&[], 5.0), None);
    }

    #[test]
    fn a_cut_and_a_reversal_keep_the_shape() {
        let curves = bend(&[(0, 0.0), (100, 10.0)]);
        let right = curves.slice(Tick(40), Tick(60)).unwrap();
        assert_eq!(right.bend, points(&[(0, 4.0), (60, 10.0)]));
        let left = curves.slice(Tick(0), Tick(40)).unwrap();
        assert_eq!(left.bend, points(&[(0, 0.0), (40, 4.0)]));
        let back = curves.reversed(Tick(100)).unwrap();
        assert_eq!(back.bend, points(&[(0, 10.0), (100, 0.0)]));
    }

    #[test]
    fn joining_two_cut_halves_plays_the_whole_curve() {
        let curves = bend(&[(0, 0.0), (100, 10.0)]);
        let left = curves.slice(Tick(0), Tick(50)).unwrap();
        let right = curves.slice(Tick(50), Tick(50)).unwrap();
        let joined = left.joined(Tick(50), &right).unwrap();
        assert!(joined.is_valid());
        for at in [0.0, 25.0, 50.0, 75.0, 100.0] {
            let value = curve_value(&joined.bend, at).unwrap();
            assert!((f64::from(value) - at / 10.0).abs() < 0.11, "{at}: {value}");
        }
        let onto_plain = NoteCurves::default().joined(Tick(50), &right).unwrap();
        assert_eq!(curve_value(&onto_plain.bend, 49.0), Some(0.0));
        assert_eq!(curve_value(&onto_plain.bend, 50.0), Some(5.0));
    }

    #[test]
    fn recorded_samples_thin_out_but_keep_corners_and_holds() {
        let ramp: Vec<CurvePoint> = (0..200)
            .map(|at| CurvePoint {
                at: Tick(at),
                value: at as f32 / 100.0,
            })
            .collect();
        assert_eq!(curve_from_samples(ExpressionKind::Bend, &ramp).len(), 2);
        let jump = points(&[(0, 0.0), (500, 2.0)]);
        let curve = curve_from_samples(ExpressionKind::Bend, &jump);
        assert_eq!(curve_value(&curve, 499.0), Some(0.0));
        assert_eq!(curve_value(&curve, 500.0), Some(2.0));
        let rest = points(&[(0, 0.0), (10, 0.0)]);
        assert!(curve_from_samples(ExpressionKind::Bend, &rest).is_empty());
    }

    #[test]
    fn noisy_samples_stay_within_the_point_limit() {
        let noise: Vec<CurvePoint> = (0..5_000)
            .map(|at| CurvePoint {
                at: Tick(at),
                value: if at % 2 == 0 { 0.0 } else { 1.0 },
            })
            .collect();
        let curve = curve_from_samples(ExpressionKind::Pressure, &noise);
        assert!(curve.len() <= NOTE_CURVE_POINTS_MAX);
    }

    #[test]
    fn disorder_and_range_are_rejected() {
        assert!(bend(&[(0, 0.0), (1, 96.0)]).is_valid());
        assert!(!bend(&[(1, 0.0), (1, 1.0)]).is_valid());
        assert!(!bend(&[(0, 97.0)]).is_valid());
        assert!(!bend(&[(0, f32::NAN)]).is_valid());
    }
}
