//! A topology-preserving state-variable filter: a band-pass with unity gain
//! at its centre, or a high-pass. Coefficients are plain numbers, so
//! retuning never allocates.

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct BandPass {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: f64,
    ic2: f64,
}

impl BandPass {
    /// Centres the band on `freq` with quality `q`.
    pub(super) fn tune(&mut self, freq: f64, q: f64, rate: f64) {
        let g = (PI * freq / rate).tan();
        self.k = 1.0 / q.max(1.0e-3);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    pub(super) fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    #[inline]
    pub(super) fn process(&mut self, input: f32) -> f32 {
        let v3 = f64::from(input) - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (self.k * v1) as f32
    }

    /// The high-pass output for `input`. Use one filter for one output only.
    #[inline]
    pub(super) fn high(&mut self, input: f32) -> f32 {
        let x = f64::from(input);
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (x - self.k * v1 - v2) as f32
    }
}
