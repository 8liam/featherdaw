//! Pictures of a Prism patch for its editor: one wavetable cycle, a filter's
//! response, an LFO shape and an envelope. Pure functions of parameter
//! values, read from the same tables and formulas the voices play.

use std::f64::consts::{PI, TAU};

use super::config::*;
use super::patch::lfo_value;
use super::tables::{builtin, frame_position};

/// Sample rate the filter picture assumes.
const PREVIEW_RATE: f64 = 48_000.0;
/// Frequency span of the filter picture, in hertz.
const RESPONSE_LOW_HZ: f64 = 20.0;
const RESPONSE_HIGH_HZ: f64 = 20_000.0;
/// Gain at the bottom and top of the filter picture, in decibels.
const RESPONSE_FLOOR_DB: f64 = -36.0;
const RESPONSE_CEILING_DB: f64 = 18.0;
/// Cycles a random LFO shape shows, so its steps are visible.
const RANDOM_CYCLES: f64 = 4.0;
/// Points on each bent envelope segment.
const SEGMENT_POINTS: usize = 12;
/// Steepness of a bent envelope segment.
const SEGMENT_BEND: f64 = 4.0;
/// Share of the envelope picture the sustain plateau takes.
const SUSTAIN_WIDTH: f64 = 0.2;
/// Long stage times are compressed by this power so short stages stay visible.
const TIME_EXPONENT: f64 = 0.5;

/// A point of a picture: x and y from 0.0 to 1.0, y up.
pub type PreviewPoint = [f32; 2];

/// `points` samples of one cycle of `table` at scan `position` (0.0 to
/// 1.0), from -1.0 to 1.0. The imported table shows the first built-in one,
/// as it plays while no file is loaded.
pub fn table_cycle(table: usize, position: f64, points: usize) -> Vec<f32> {
    let tables = builtin();
    let Some(table) = tables.get(table).or_else(|| tables.first()) else {
        return vec![0.0; points];
    };
    let (first, mix) = frame_position(table, position);
    (0..points)
        .map(|index| {
            let phase = index as f64 / points.max(1) as f64;
            table.read(first, mix, 0, phase).clamp(-1.0, 1.0)
        })
        .collect()
}

/// The response of a filter of type `kind` at `cutoff` hertz and
/// `resonance` (0.0 to 1.0), as `points` points on a log frequency axis.
pub fn filter_response(
    kind: usize,
    cutoff: f64,
    resonance: f64,
    points: usize,
) -> Vec<PreviewPoint> {
    let cutoff = cutoff.clamp(MIN_CUTOFF_HZ, PREVIEW_RATE * MAX_CUTOFF_RATIO);
    let resonance = resonance.clamp(0.0, 1.0);
    let octaves = (RESPONSE_HIGH_HZ / RESPONSE_LOW_HZ).log2();
    let last = points.saturating_sub(1).max(1) as f64;
    (0..points)
        .map(|index| {
            let x = index as f64 / last;
            let hz = RESPONSE_LOW_HZ * (x * octaves).exp2();
            let gain = magnitude(kind, cutoff, resonance, hz);
            let db = 20.0 * gain.max(f64::MIN_POSITIVE).log10();
            let y = (db - RESPONSE_FLOOR_DB) / (RESPONSE_CEILING_DB - RESPONSE_FLOOR_DB);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// Gain of the voice filter at `hz`: the state-variable filter's outputs
/// after the bilinear transform, or the feedback comb.
fn magnitude(kind: usize, cutoff: f64, resonance: f64, hz: f64) -> f64 {
    if kind == FILTER_TYPE_LABELS.len() - 1 {
        let delay = (PREVIEW_RATE / cutoff).clamp(2.0, (COMB_LEN - 2) as f64);
        let feedback = resonance * COMB_MAX_FEEDBACK;
        let angle = TAU * hz / PREVIEW_RATE * delay;
        let (re, im) = (1.0 - feedback * angle.cos(), feedback * angle.sin());
        return (1.0 - feedback * 0.5) / re.hypot(im);
    }
    let damping = DAMPING_OPEN + (DAMPING_RESONANT - DAMPING_OPEN) * resonance;
    let g = (PI * cutoff / PREVIEW_RATE).tan();
    // The analog frequency the bilinear transform maps `hz` to, over the cutoff.
    let w = (PI * hz.min(PREVIEW_RATE * 0.5 - 1.0) / PREVIEW_RATE).tan() / g;
    let denominator = (1.0 - w * w).hypot(damping * w);
    let numerator = match kind {
        FILTER_LOW => 1.0,
        FILTER_HIGH => w * w,
        FILTER_BAND => w,
        FILTER_NOTCH => (1.0 - w * w).abs(),
        _ => denominator,
    };
    numerator / denominator
}

/// `points` points of LFO `shape` from -1.0 (bottom) to 1.0 (top), over one
/// cycle, or several for the random shapes.
pub fn lfo_curve(shape: usize, points: usize) -> Vec<PreviewPoint> {
    let cycles = if shape == LFO_RANDOM || shape == LFO_SMOOTH_RANDOM {
        RANDOM_CYCLES
    } else {
        1.0
    };
    let last = points.saturating_sub(1).max(1) as f64;
    (0..points)
        .map(|index| {
            let x = index as f64 / last;
            // Stay just inside the cycle, so the last point is not the next one.
            let at = (x * cycles).min(cycles - f64::EPSILON);
            let value = lfo_value(shape, at);
            [x as f32, (0.5 + 0.5 * value) as f32]
        })
        .collect()
}

/// Times of an envelope's stages, in any one unit, and its sustain level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeShape {
    pub attack: f64,
    pub hold: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

/// An attack, hold, decay, sustain, release picture. Decay and release bend
/// like the exponential stages they show.
pub fn envelope_curve(shape: EnvelopeShape) -> Vec<PreviewPoint> {
    let scale = |time: f64| time.max(0.0).powf(TIME_EXPONENT);
    let [attack, hold, decay, release] =
        [shape.attack, shape.hold, shape.decay, shape.release].map(scale);
    let total = attack + hold + decay + release;
    let spare = 1.0 - SUSTAIN_WIDTH;
    let width = |time: f64| {
        if total > 0.0 {
            time / total * spare
        } else {
            spare / 4.0
        }
    };
    let sustain = shape.sustain.clamp(0.0, 1.0);
    let attack_end = width(attack);
    let hold_end = attack_end + width(hold);
    let decay_end = hold_end + width(decay);
    let release_start = decay_end + SUSTAIN_WIDTH;
    let mut points = vec![[0.0, 0.0], [attack_end as f32, 1.0], [hold_end as f32, 1.0]];
    bend(&mut points, hold_end, decay_end, 1.0, sustain);
    points.push([release_start as f32, sustain as f32]);
    bend(&mut points, release_start, 1.0, sustain, 0.0);
    points
}

/// Appends an exponential-looking fall from `(x0, from)` to `(x1, to)`.
fn bend(points: &mut Vec<PreviewPoint>, x0: f64, x1: f64, from: f64, to: f64) {
    let floor = (-SEGMENT_BEND).exp();
    for step in 1..=SEGMENT_POINTS {
        let t = step as f64 / SEGMENT_POINTS as f64;
        let fall = (1.0 - (-SEGMENT_BEND * t).exp()) / (1.0 - floor);
        let x = x0 + (x1 - x0) * t;
        points.push([x as f32, (from + (to - from) * fall) as f32]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTS: usize = 128;

    /// The y of `curve` nearest `hz` on the log axis.
    fn level_at(curve: &[PreviewPoint], hz: f64) -> f32 {
        let octaves = (RESPONSE_HIGH_HZ / RESPONSE_LOW_HZ).log2();
        let x = ((hz / RESPONSE_LOW_HZ).log2() / octaves) as f32;
        curve
            .iter()
            .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
            .map_or(0.0, |point| point[1])
    }

    #[test]
    fn table_cycles_stay_in_range_and_scan() {
        for (table, label) in TABLE_LABELS.iter().enumerate() {
            let start = table_cycle(table, 0.0, POINTS);
            let end = table_cycle(table, 1.0, POINTS);
            assert_eq!(start.len(), POINTS);
            assert!(start.iter().chain(&end).all(|s| (-1.0..=1.0).contains(s)));
            if table < USER_TABLE {
                assert_ne!(start, end, "{label} does not scan");
            }
        }
    }

    #[test]
    fn imported_and_unknown_tables_show_the_first() {
        let first = table_cycle(0, 0.5, POINTS);
        assert_eq!(table_cycle(USER_TABLE, 0.5, POINTS), first);
        assert_eq!(table_cycle(usize::MAX, 0.5, POINTS), first);
    }

    #[test]
    fn low_pass_falls_and_high_pass_rises() {
        let cutoff = 1_000.0;
        let low = filter_response(FILTER_LOW, cutoff, 0.0, POINTS);
        let high = filter_response(FILTER_HIGH, cutoff, 0.0, POINTS);
        assert!(level_at(&low, cutoff * 10.0) < level_at(&low, cutoff * 0.1));
        assert!(level_at(&high, cutoff * 10.0) > level_at(&high, cutoff * 0.1));
        assert!(
            low.iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }

    #[test]
    fn resonance_lifts_the_cutoff_peak() {
        let cutoff = 2_000.0;
        let flat = filter_response(FILTER_LOW, cutoff, 0.0, POINTS);
        let sharp = filter_response(FILTER_LOW, cutoff, 0.9, POINTS);
        assert!(level_at(&sharp, cutoff) > level_at(&flat, cutoff));
    }

    #[test]
    fn band_pass_and_notch_centre_on_the_cutoff() {
        let cutoff = 1_000.0;
        let band = filter_response(FILTER_BAND, cutoff, 0.5, POINTS);
        let notch = filter_response(FILTER_NOTCH, cutoff, 0.0, POINTS);
        assert!(level_at(&band, cutoff) > level_at(&band, cutoff * 8.0));
        assert!(level_at(&notch, cutoff) < level_at(&notch, cutoff * 8.0));
    }

    #[test]
    fn lfo_curve_matches_the_lfo() {
        for shape in 0..LFO_SHAPE_LABELS.len() {
            let curve = lfo_curve(shape, POINTS);
            assert_eq!(curve.len(), POINTS);
            if shape == LFO_RANDOM || shape == LFO_SMOOTH_RANDOM {
                continue;
            }
            let [x, y] = curve[POINTS / 3];
            let expected = 0.5 + 0.5 * lfo_value(shape, f64::from(x));
            assert!((f64::from(y) - expected).abs() < 1e-6, "shape {shape}");
        }
    }

    #[test]
    fn envelope_rises_holds_and_releases_to_zero() {
        let curve = envelope_curve(EnvelopeShape {
            attack: 10.0,
            hold: 20.0,
            decay: 100.0,
            sustain: 0.5,
            release: 200.0,
        });
        assert_eq!(curve.first(), Some(&[0.0, 0.0]));
        assert_eq!(curve[1][1], 1.0);
        assert_eq!(curve[2][1], 1.0);
        assert!(curve[2][0] > curve[1][0]);
        let last = curve.last().copied().unwrap_or_default();
        assert!((last[0] - 1.0).abs() < 1e-6 && last[1].abs() < 1e-6);
        assert!(curve.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
    }
}
