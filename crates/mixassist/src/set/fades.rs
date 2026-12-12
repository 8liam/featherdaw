//! Crossfade envelopes as automation points.

use std::f64::consts::FRAC_PI_2;

use studio_control::{CurveSpec, PointSpec};
use studio_core::Tick;

use crate::config::CURVE_POINTS;
use crate::types::CrossfadeCurve;

/// Where a track's fades sit, in ticks from the track's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FadeSpan {
    /// Clip length.
    pub(crate) length: u64,
    /// Fade-in length; 0 for the first track.
    pub(crate) fade_in: u64,
    /// Fade-out length; 0 for the last track.
    pub(crate) fade_out: u64,
}

/// Fade gain at `t` in 0..=1 of a fade-in.
fn fade_gain(curve: CrossfadeCurve, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match curve {
        CrossfadeCurve::Linear => t,
        CrossfadeCurve::EqualPower | CrossfadeCurve::BassSwap => (t * FRAC_PI_2).sin(),
    }
}

fn point(time: u64, value: f64, curve: CurveSpec) -> PointSpec {
    PointSpec {
        time: Tick(time),
        value: value.clamp(0.0, 1.0) as f32,
        curve: Some(curve),
        tension: None,
    }
}

/// Keeps the first point at each time.
fn dedupe(mut points: Vec<PointSpec>) -> Vec<PointSpec> {
    points.dedup_by_key(|point| point.time);
    points
}

/// Volume envelope over the whole clip: fade in to `level`, hold, fade out.
/// `level` is the knob position of the track's matched gain.
pub(crate) fn volume_points(span: FadeSpan, level: f64, curve: CrossfadeCurve) -> Vec<PointSpec> {
    let steps = u64::from(CURVE_POINTS);
    let mut points = Vec::new();
    if span.fade_in > 0 {
        for step in 0..=steps {
            let time = span.fade_in * step / steps;
            let gain = fade_gain(curve, step as f64 / steps as f64);
            points.push(point(time, level * gain, CurveSpec::Single));
        }
    } else {
        points.push(point(0, level, CurveSpec::Single));
    }
    if span.fade_out > 0 {
        let start = span.length.saturating_sub(span.fade_out);
        for step in 0..=steps {
            let time = start + span.fade_out * step / steps;
            let gain = fade_gain(curve, 1.0 - step as f64 / steps as f64);
            points.push(point(time, level * gain, CurveSpec::Single));
        }
    } else {
        points.push(point(span.length, level, CurveSpec::Single));
    }
    dedupe(points)
}

/// High-pass cutoff envelope of a bass swap: the bass stays out until the
/// middle of the fade-in and leaves at the middle of the fade-out. `open`
/// and `closed` are knob positions of the cutoff.
pub(crate) fn bass_swap_points(span: FadeSpan, open: f64, closed: f64) -> Vec<PointSpec> {
    let mut points = Vec::new();
    if span.fade_in > 0 {
        points.push(point(0, closed, CurveSpec::Hold));
        points.push(point(span.fade_in / 2, open, CurveSpec::Hold));
    } else {
        points.push(point(0, open, CurveSpec::Hold));
    }
    if span.fade_out > 0 {
        let swap = span.length.saturating_sub(span.fade_out / 2);
        points.push(point(swap, closed, CurveSpec::Hold));
        points.push(point(span.length, closed, CurveSpec::Hold));
    } else {
        points.push(point(span.length, open, CurveSpec::Hold));
    }
    dedupe(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPAN: FadeSpan = FadeSpan {
        length: 1_000,
        fade_in: 200,
        fade_out: 300,
    };

    #[test]
    fn volume_covers_the_clip_and_fades_at_both_ends() {
        let points = volume_points(SPAN, 0.5, CrossfadeCurve::EqualPower);
        assert_eq!(
            points.first().map(|p| (p.time, p.value)),
            Some((Tick(0), 0.0))
        );
        assert_eq!(
            points.last().map(|p| (p.time, p.value)),
            Some((Tick(1_000), 0.0))
        );
        let held = points.iter().find(|p| p.time == Tick(200)).map(|p| p.value);
        assert_eq!(held, Some(0.5));
        assert!(points.windows(2).all(|pair| pair[0].time < pair[1].time));
    }

    #[test]
    fn equal_power_midpoint_is_minus_three_db() {
        let gain = fade_gain(CrossfadeCurve::EqualPower, 0.5);
        assert!((gain - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
        assert_eq!(fade_gain(CrossfadeCurve::Linear, 0.5), 0.5);
    }

    #[test]
    fn first_track_starts_at_full_level() {
        let span = FadeSpan { fade_in: 0, ..SPAN };
        let points = volume_points(span, 0.4, CrossfadeCurve::Linear);
        assert_eq!(points[0].value, 0.4);
    }

    #[test]
    fn bass_swaps_at_the_fade_middles() {
        let points = bass_swap_points(SPAN, 0.0, 0.3);
        let times: Vec<u64> = points.iter().map(|p| p.time.0).collect();
        assert_eq!(times, [0, 100, 850, 1_000]);
        assert_eq!(points[1].value, 0.0);
        assert_eq!(points[2].value, 0.3);
    }
}
