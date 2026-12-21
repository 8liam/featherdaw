//! RBJ cookbook biquads.

use super::config::{BUTTERWORTH_Q, MAX_FREQ_RATIO, MIN_FREQ, PI};
use super::util::flush_denormal;

/// Normalised biquad coefficients (`a0` is 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::builtin) struct Coeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Coeffs {
    /// Passes the signal unchanged.
    pub(in crate::builtin) const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn from_raw(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
        }
    }

    /// Sine, cosine and alpha of the cookbook, with the frequency kept stable.
    fn terms(freq: f64, q: f64, sample_rate: f64) -> (f64, f64, f64) {
        let freq = freq.clamp(MIN_FREQ, sample_rate * MAX_FREQ_RATIO);
        let w0 = 2.0 * PI * freq / sample_rate;
        let (sin, cos) = w0.sin_cos();
        (sin, cos, sin / (2.0 * q.max(1.0e-3)))
    }

    pub(in crate::builtin) fn low_pass(freq: f64, q: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        let half = (1.0 - cos) / 2.0;
        Self::from_raw(
            [half, 1.0 - cos, half],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub(in crate::builtin) fn high_pass(freq: f64, q: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        let half = (1.0 + cos) / 2.0;
        Self::from_raw(
            [half, -(1.0 + cos), half],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub(in crate::builtin) fn peaking(freq: f64, q: f64, gain_db: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        Self::from_raw(
            [1.0 + alpha * amp, -2.0 * cos, 1.0 - alpha * amp],
            [1.0 + alpha / amp, -2.0 * cos, 1.0 - alpha / amp],
        )
    }

    pub(in crate::builtin) fn low_shelf(freq: f64, q: f64, gain_db: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        let root = 2.0 * amp.sqrt() * alpha;
        Self::from_raw(
            [
                amp * ((amp + 1.0) - (amp - 1.0) * cos + root),
                2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cos),
                amp * ((amp + 1.0) - (amp - 1.0) * cos - root),
            ],
            [
                (amp + 1.0) + (amp - 1.0) * cos + root,
                -2.0 * ((amp - 1.0) + (amp + 1.0) * cos),
                (amp + 1.0) + (amp - 1.0) * cos - root,
            ],
        )
    }

    pub(in crate::builtin) fn high_shelf(
        freq: f64,
        q: f64,
        gain_db: f64,
        sample_rate: f64,
    ) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        let root = 2.0 * amp.sqrt() * alpha;
        Self::from_raw(
            [
                amp * ((amp + 1.0) + (amp - 1.0) * cos + root),
                -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos),
                amp * ((amp + 1.0) + (amp - 1.0) * cos - root),
            ],
            [
                (amp + 1.0) - (amp - 1.0) * cos + root,
                2.0 * ((amp - 1.0) - (amp + 1.0) * cos),
                (amp + 1.0) - (amp - 1.0) * cos - root,
            ],
        )
    }

    /// Band-pass with 0 dB at the centre.
    pub(in crate::builtin) fn band_pass(freq: f64, q: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        Self::from_raw([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// Notch that removes the centre frequency.
    pub(in crate::builtin) fn notch(freq: f64, q: f64, sample_rate: f64) -> Self {
        let (_, cos, alpha) = Self::terms(freq, q, sample_rate);
        Self::from_raw(
            [1.0, -2.0 * cos, 1.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// Magnitude of the response at `freq`, as a linear gain.
    pub(in crate::builtin) fn magnitude(&self, freq: f64, sample_rate: f64) -> f64 {
        let w = 2.0 * PI * freq / sample_rate;
        let (sin1, cos1) = w.sin_cos();
        let (sin2, cos2) = (2.0 * w).sin_cos();
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        ((num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im).max(1.0e-30))
            .sqrt()
    }

    /// Butterworth low-pass, for splitting bands and oversampling.
    pub(in crate::builtin) fn butterworth_low_pass(freq: f64, sample_rate: f64) -> Self {
        Self::low_pass(freq, BUTTERWORTH_Q, sample_rate)
    }
}

/// One filter channel (transposed direct form II, `f64` state).
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct Biquad {
    coeffs: Coeffs,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub(in crate::builtin) const fn new() -> Self {
        Self {
            coeffs: Coeffs::IDENTITY,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(in crate::builtin) fn set(&mut self, coeffs: Coeffs) {
        self.coeffs = coeffs;
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Both state values, for tests that check the state settles.
    #[cfg(test)]
    pub(in crate::builtin) fn state(&self) -> [f64; 2] {
        [self.z1, self.z2]
    }

    /// Zeroes state that has decayed below `floor`, so it never goes
    /// denormal while the input is silent.
    pub(in crate::builtin) fn flush(&mut self, floor: f64) {
        if self.z1.abs() < floor {
            self.z1 = 0.0;
        }
        if self.z2.abs() < floor {
            self.z2 = 0.0;
        }
    }

    #[inline]
    pub(in crate::builtin) fn process(&mut self, input: f32) -> f32 {
        let x = f64::from(input);
        let c = &self.coeffs;
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        // A decaying state is still normal as f64 long after its f32 value
        // turns subnormal, so the output is flushed here.
        flush_denormal(y as f32)
    }
}
