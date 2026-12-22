//! Reading audio between frames.

use std::f64::consts::PI;

use super::config::{ON_FRAME, SINC_CROSSINGS, SINC_STEPS};

/// A windowed sinc table. Reading slower than one frame per frame would
/// need no filter; reading faster lowers the cutoff so nothing folds back.
pub(super) struct Sinc {
    table: Vec<f32>,
}

impl Sinc {
    pub(super) fn new() -> Self {
        let last = SINC_CROSSINGS * SINC_STEPS;
        // One spare entry, so interpolating at the end stays inside.
        let table = (0..=last + 1)
            .map(|index| {
                if index == 0 {
                    return 1.0;
                }
                if index >= last {
                    return 0.0;
                }
                let x = index as f64 / SINC_STEPS as f64;
                // A Blackman window over the whole kernel.
                let w = PI * index as f64 / last as f64;
                let window = 0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos();
                ((PI * x).sin() / (PI * x) * window) as f32
            })
            .collect();
        Self { table }
    }

    fn at(&self, x: f64) -> f32 {
        let position = x.abs() * SINC_STEPS as f64;
        let index = position as usize;
        let (Some(near), Some(far)) = (self.table.get(index), self.table.get(index + 1)) else {
            return 0.0;
        };
        near + (far - near) * (position - index as f64) as f32
    }

    /// `samples` at the fractional frame `at`, band-limited for reading
    /// `speed` frames per frame. Silence lies outside the samples.
    pub(super) fn read(&self, samples: &[f32], at: f64, speed: f64) -> f32 {
        let nearest = at.round();
        if speed <= 1.0 && (at - nearest).abs() < ON_FRAME {
            return if nearest < 0.0 {
                0.0
            } else {
                samples.get(nearest as usize).copied().unwrap_or(0.0)
            };
        }
        let cutoff = 1.0 / speed.max(1.0);
        let reach = SINC_CROSSINGS as f64 / cutoff;
        let first = (at - reach).ceil().max(0.0) as usize;
        let last = ((at + reach).floor() + 1.0).max(0.0) as usize;
        let Some(near) = samples.get(first..last.min(samples.len())) else {
            return 0.0;
        };
        let sum: f32 = near
            .iter()
            .enumerate()
            .map(|(offset, sample)| sample * self.at((at - (first + offset) as f64) * cutoff))
            .sum();
        sum * cutoff as f32
    }
}
