//! Unit conversions and one-pole helpers.

use super::config::{DB_PER_DECADE, DC_CUTOFF, DENORMAL_FLOOR, MS_PER_SECOND, PI, SILENCE};

#[inline]
pub(in crate::builtin) fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / DB_PER_DECADE)
}

/// Decibels of a linear amplitude, floored at silence.
#[inline]
pub(in crate::builtin) fn lin_to_db(lin: f32) -> f32 {
    DB_PER_DECADE * lin.max(SILENCE).log10()
}

/// Milliseconds as a whole number of frames.
pub(in crate::builtin) fn ms_to_frames(ms: f64, sample_rate: f64) -> usize {
    (ms / MS_PER_SECOND * sample_rate).round().max(0.0) as usize
}

/// Smoothing coefficient that reaches 63% of a step in `ms`.
pub(in crate::builtin) fn time_coef(ms: f64, sample_rate: f64) -> f32 {
    let frames = (ms / MS_PER_SECOND * sample_rate).max(1.0e-3);
    (-1.0 / frames).exp() as f32
}

/// Coefficient of a one-pole low-pass at `freq`.
pub(in crate::builtin) fn one_pole_coef(freq: f64, sample_rate: f64) -> f32 {
    (-2.0 * PI * freq / sample_rate).exp() as f32
}

/// Zeroes values that are close to denormal.
#[inline]
pub(in crate::builtin) fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

/// A one-pole high-pass that removes DC.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct DcBlocker {
    coef: f32,
    last_in: f32,
    last_out: f32,
}

impl DcBlocker {
    pub(in crate::builtin) const fn new() -> Self {
        Self {
            coef: 0.0,
            last_in: 0.0,
            last_out: 0.0,
        }
    }

    pub(in crate::builtin) fn set_rate(&mut self, sample_rate: f64) {
        self.coef = one_pole_coef(DC_CUTOFF, sample_rate);
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.last_in = 0.0;
        self.last_out = 0.0;
    }

    #[inline]
    pub(in crate::builtin) fn process(&mut self, input: f32) -> f32 {
        let output = flush_denormal(input - self.last_in + self.coef * self.last_out);
        self.last_in = input;
        self.last_out = output;
        output
    }
}
