//! Brings the oversampled sync and FM oscillators back to the working rate: a
//! Kaiser-windowed low pass, evaluated once per output frame.

use std::f64::consts::{PI, TAU};

use super::config::*;
use crate::config::CHANNELS;

/// Products summed side by side, so the compiler can use vector registers.
const LANES: usize = 8;

/// The filter's taps, symmetric and adding up to 1.
pub(super) struct Taps([f32; DECIMATOR_TAPS]);

/// The zeroth-order modified Bessel function, by its power series.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while term > sum * f64::EPSILON {
        term *= (x / (2.0 * k)).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}

impl Taps {
    pub(super) fn new() -> Self {
        let centre = (DECIMATOR_TAPS - 1) as f64 / 2.0;
        let taps: [f64; DECIMATOR_TAPS] = std::array::from_fn(|index| {
            // An even count never lands on the centre.
            let offset = index as f64 - centre;
            let sinc = (TAU * DECIMATOR_CORNER * offset).sin() / (PI * offset);
            sinc * bessel(DECIMATOR_BETA * (1.0 - (offset / centre).powi(2)).max(0.0).sqrt())
        });
        let sum: f64 = taps.iter().sum();
        Self(taps.map(|tap| (tap / sum) as f32))
    }

    #[inline]
    fn dot(&self, values: &[f32]) -> f64 {
        let mut sums = [0.0_f32; LANES];
        let (taps, _) = self.0.as_chunks::<LANES>();
        let (values, _) = values.as_chunks::<LANES>();
        for (taps, values) in taps.iter().zip(values) {
            for lane in 0..LANES {
                sums[lane] += taps[lane] * values[lane];
            }
        }
        f64::from(sums.iter().sum::<f32>())
    }
}

/// One voice's recent oversampled frames, stored twice so the last
/// `DECIMATOR_TAPS` always read as one slice.
pub(super) struct Decimator {
    history: [[f32; 2 * DECIMATOR_TAPS]; CHANNELS],
    newest: usize,
}

impl Default for Decimator {
    fn default() -> Self {
        Self {
            history: [[0.0; 2 * DECIMATOR_TAPS]; CHANNELS],
            newest: 0,
        }
    }
}

impl Decimator {
    #[inline]
    pub(super) fn push(&mut self, frame: [f64; CHANNELS]) {
        self.newest = (self.newest + DECIMATOR_TAPS - 1) % DECIMATOR_TAPS;
        for (history, sample) in self.history.iter_mut().zip(frame) {
            history[self.newest] = sample as f32;
            history[self.newest + DECIMATOR_TAPS] = sample as f32;
        }
    }

    #[inline]
    pub(super) fn output(&self, taps: &Taps) -> [f64; CHANNELS] {
        self.history
            .each_ref()
            .map(|history| taps.dot(&history[self.newest..self.newest + DECIMATOR_TAPS]))
    }
}
