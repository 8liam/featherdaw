//! A Linkwitz-Riley band splitter whose bands sum back to an allpass.
//!
//! Each split is a 4th-order Linkwitz-Riley pair (two Butterworth biquads in
//! series). The band below split `k` also runs through a 2nd-order allpass at
//! every higher split, which is what the low and high halves of that split
//! add up to, so all bands keep the same phase and their sum is flat.

use super::config::{CROSSOVER_MAX_RATIO, CROSSOVER_MIN_SPACING, MAX_BANDS, MAX_CROSSOVERS};
use crate::builtin::dsp::{BUTTERWORTH_Q, Biquad, Coeffs, PI, flush_denormal};
use crate::config::CHANNELS;

/// Two identical Butterworth biquads in series.
#[derive(Clone, Copy)]
struct Lr4 {
    stages: [Biquad; 2],
}

impl Lr4 {
    const fn new() -> Self {
        Self {
            stages: [Biquad::new(), Biquad::new()],
        }
    }

    fn set(&mut self, coeffs: Coeffs) {
        self.stages.iter_mut().for_each(|stage| stage.set(coeffs));
    }

    fn reset(&mut self) {
        self.stages.iter_mut().for_each(Biquad::reset);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let [first, second] = &mut self.stages;
        second.process(first.process(input))
    }
}

/// A 2nd-order allpass (transposed direct form II, `f64` state).
#[derive(Clone, Copy)]
struct Allpass {
    b0: f64,
    b1: f64,
    z1: f64,
    z2: f64,
}

impl Allpass {
    const fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// The allpass a Linkwitz-Riley split at `freq` sums to.
    fn set(&mut self, freq: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        // b2 is 1 and a1 equals b1, a2 equals b0, after normalising.
        self.b0 = (1.0 - alpha) / a0;
        self.b1 = -2.0 * cos / a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = f64::from(input);
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.b1 * y + self.z2;
        self.z2 = x - self.b0 * y;
        flush_denormal(y as f32)
    }
}

/// Splits a stereo signal into up to `MAX_BANDS` bands. Allocation free.
pub(in crate::builtin) struct BandSplitter {
    bands: usize,
    low: [[Lr4; CHANNELS]; MAX_CROSSOVERS],
    high: [[Lr4; CHANNELS]; MAX_CROSSOVERS],
    /// `allpass[band][split]`, used where `split > band`.
    allpass: [[[Allpass; CHANNELS]; MAX_CROSSOVERS]; MAX_CROSSOVERS],
}

impl BandSplitter {
    pub(in crate::builtin) const fn new() -> Self {
        Self {
            bands: 1,
            low: [[Lr4::new(); CHANNELS]; MAX_CROSSOVERS],
            high: [[Lr4::new(); CHANNELS]; MAX_CROSSOVERS],
            allpass: [[[Allpass::new(); CHANNELS]; MAX_CROSSOVERS]; MAX_CROSSOVERS],
        }
    }

    /// Bands in use.
    pub(in crate::builtin) fn bands(&self) -> usize {
        self.bands
    }

    /// Sets the band count (1 to `MAX_BANDS`) and the crossover frequencies.
    /// Only the first `bands - 1` frequencies are used. They are made to
    /// rise by at least `CROSSOVER_MIN_SPACING` and to stay under Nyquist.
    pub(in crate::builtin) fn configure(
        &mut self,
        bands: usize,
        wanted: &[f64; MAX_CROSSOVERS],
        sample_rate: f64,
    ) {
        let bands = bands.clamp(1, MAX_BANDS);
        if bands != self.bands {
            self.bands = bands;
            self.reset();
        }
        let top = sample_rate * CROSSOVER_MAX_RATIO;
        let mut freqs = [0.0; MAX_CROSSOVERS];
        let mut floor = 0.0_f64;
        for (split, freq) in freqs.iter_mut().enumerate().take(bands - 1) {
            *freq = wanted[split].max(floor).min(top);
            floor = *freq * CROSSOVER_MIN_SPACING;
        }
        for (split, freq) in freqs.iter().enumerate().take(bands - 1) {
            let low = Coeffs::butterworth_low_pass(*freq, sample_rate);
            let high = Coeffs::high_pass(*freq, BUTTERWORTH_Q, sample_rate);
            self.low[split].iter_mut().for_each(|f| f.set(low));
            self.high[split].iter_mut().for_each(|f| f.set(high));
            for row in &mut self.allpass[..split] {
                row[split]
                    .iter_mut()
                    .for_each(|f| f.set(*freq, sample_rate));
            }
        }
    }

    pub(in crate::builtin) fn reset(&mut self) {
        for filters in self.low.iter_mut().chain(self.high.iter_mut()) {
            filters.iter_mut().for_each(Lr4::reset);
        }
        for row in &mut self.allpass {
            for filters in row {
                filters.iter_mut().for_each(Allpass::reset);
            }
        }
    }

    /// Splits one sample of `channel` into `out[..bands]`, lowest first.
    #[inline]
    pub(in crate::builtin) fn split(
        &mut self,
        channel: usize,
        input: f32,
        out: &mut [f32; MAX_BANDS],
    ) {
        let last = self.bands - 1;
        let mut rest = input;
        for split in 0..last {
            let mut band = self.low[split][channel].process(rest);
            rest = self.high[split][channel].process(rest);
            for filters in &mut self.allpass[split][split + 1..last] {
                band = filters[channel].process(band);
            }
            out[split] = band;
        }
        out[last] = rest;
    }
}
