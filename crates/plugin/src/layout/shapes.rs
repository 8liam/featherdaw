//! Pictures built-in editors share: oscillator cycles, filter responses and
//! falling envelopes.

use std::f64::consts::TAU;

use super::config::{
    CURVE_POINTS, FILTER_CEILING_DB, FILTER_FLOOR_DB, FILTER_MAX_HZ, FILTER_MIN_HZ, FILTER_PEAK_DB,
    NOISE_SEED, PULSE_WIDTH, RESONANCE_Q_MIN, RESONANCE_Q_RANGE,
};
use super::types::CurvePoints;

/// A basic oscillator shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WaveShape {
    /// A sine.
    Sine,
    /// A triangle.
    Triangle,
    /// A rising saw.
    Saw,
    /// A square.
    Square,
    /// A pulse high for this share of the cycle, 0 to 1.
    Pulse(f64),
    /// Noise, drawn as a fixed random line.
    Noise,
}

impl WaveShape {
    /// The value of the shape at `phase` (0 to 1), -1 to 1.
    pub fn at(self, phase: f64) -> f64 {
        let phase = phase.rem_euclid(1.0);
        match self {
            Self::Sine => (TAU * phase).sin(),
            Self::Triangle => triangle(phase),
            Self::Saw => 2.0 * phase - 1.0,
            Self::Square => Self::Pulse(PULSE_WIDTH).at(phase),
            Self::Pulse(width) => {
                if phase < width.clamp(0.0, 1.0) {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::Noise => noise(phase),
        }
    }
}

/// A triangle that starts at 0, peaks at a quarter and dips at three
/// quarters.
fn triangle(phase: f64) -> f64 {
    if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    }
}

/// A repeatable random value for `phase`.
fn noise(phase: f64) -> f64 {
    let step = (phase * CURVE_POINTS as f64) as u64;
    let mut x = step.wrapping_mul(NOISE_SEED) ^ NOISE_SEED;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x % 2001) as f64 / 1000.0 - 1.0
}

/// One cycle of `shape` for a wave display: `y` 0.5 is zero.
pub fn wave_curve(shape: WaveShape) -> CurvePoints {
    cycle(|phase| shape.at(phase))
}

/// One cycle of any shape `at` (phase 0 to 1 to -1 to 1) for a wave display.
pub fn cycle(at: impl Fn(f64) -> f64) -> CurvePoints {
    (0..=CURVE_POINTS)
        .map(|step| {
            let phase = step as f64 / CURVE_POINTS as f64;
            let value = at(phase).clamp(-1.0, 1.0);
            [phase as f32, (0.5 + 0.5 * value) as f32]
        })
        .collect()
}

/// The response a filter type draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterShape {
    /// No filter: a flat line.
    Off,
    /// Low pass.
    LowPass,
    /// High pass.
    HighPass,
    /// Band pass.
    BandPass,
    /// Notch.
    Notch,
}

/// The filter types "Off", "Low Pass", "High Pass" and "Band Pass", in that
/// order, as several built-ins label them.
pub const BASIC_FILTERS: [FilterShape; 4] = [
    FilterShape::Off,
    FilterShape::LowPass,
    FilterShape::HighPass,
    FilterShape::BandPass,
];

/// The entry of `choices` a choice parameter's `value` selects, or
/// `fallback` past either end.
pub fn choice_of<T: Copy>(choices: &[T], value: f64, fallback: T) -> T {
    let index = value.round();
    if index < 0.0 {
        return fallback;
    }
    choices.get(index as usize).copied().unwrap_or(fallback)
}

/// The magnitude response of a two-pole `shape` at `cutoff` hertz with
/// `resonance` 0 to 1, over a log frequency axis. `y` maps the floor to
/// ceiling decibel range onto 0 to 1.
pub fn filter_curve(shape: FilterShape, cutoff: f64, resonance: f64) -> CurvePoints {
    let q = RESONANCE_Q_MIN + resonance.clamp(0.0, 1.0) * RESONANCE_Q_RANGE;
    let cutoff = cutoff.clamp(FILTER_MIN_HZ, FILTER_MAX_HZ);
    let octaves = (FILTER_MAX_HZ / FILTER_MIN_HZ).log2();
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let hz = FILTER_MIN_HZ * 2f64.powf(octaves * x);
            let db = filter_db(shape, hz / cutoff, q);
            let y = (db - FILTER_FLOOR_DB) / (FILTER_CEILING_DB - FILTER_FLOOR_DB);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// Gain in decibels of a two-pole filter at `ratio` of its cutoff.
fn filter_db(shape: FilterShape, ratio: f64, q: f64) -> f64 {
    let w2 = ratio * ratio;
    let real = 1.0 - w2;
    let imag = ratio / q;
    let denominator = (real * real + imag * imag).sqrt().max(f64::EPSILON);
    let magnitude = match shape {
        FilterShape::Off => return 0.0,
        FilterShape::LowPass => 1.0 / denominator,
        FilterShape::HighPass => w2 / denominator,
        FilterShape::BandPass => imag / denominator,
        FilterShape::Notch => real.abs() / denominator,
    };
    (20.0 * magnitude.max(f64::MIN_POSITIVE).log10()).min(FILTER_PEAK_DB)
}

/// An exponential fall from `from` (0 to 1) to 0 over `time`, within a
/// window `span` long in the same unit. A `hold` at the top comes first.
pub fn fall_curve(from: f64, hold: f64, time: f64, span: f64) -> CurvePoints {
    let span = span.max(f64::EPSILON);
    let time = time.max(f64::EPSILON);
    let hold = hold.max(0.0);
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let t = (x * span - hold).max(0.0);
            // About -60 dB, or 0.1 %, at `time`.
            let y = from.clamp(0.0, 1.0) * (-6.9 * t / time).exp();
            [x as f32, y as f32]
        })
        .collect()
}
