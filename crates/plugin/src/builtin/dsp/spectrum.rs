//! A lock-free tap from the audio thread to a spectrum display. The audio
//! thread writes the latest samples into a ring of atomics; the UI thread
//! reads the newest window and runs the FFT. A frame read while it is being
//! overwritten only blurs one picture, so no lock is needed.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use realfft::{RealFftPlanner, RealToComplex};

use super::config::{
    DB_PER_DECADE, PI, SILENCE, SPECTRUM_FFT, SPECTRUM_FLOOR_DB, SPECTRUM_HISTORY, SPECTRUM_MAX_HZ,
    SPECTRUM_MIN_HZ, SPECTRUM_POINTS,
};
use crate::config::CHANNELS;
use crate::layout::CurvePoints;

/// Shared between a processor (writer) and its controller (reader).
pub(in crate::builtin) struct SpectrumTap {
    samples: Box<[AtomicU32]>,
    /// Frames written so far; the newest is at `write - 1`.
    write: AtomicUsize,
    /// Sample rate as `f32` bits.
    rate: AtomicU32,
    /// The FFT plan, made on the UI thread on first use.
    fft: OnceLock<Arc<dyn RealToComplex<f32>>>,
}

impl SpectrumTap {
    pub(in crate::builtin) fn new() -> Arc<Self> {
        Arc::new(Self {
            samples: (0..SPECTRUM_HISTORY).map(|_| AtomicU32::new(0)).collect(),
            write: AtomicUsize::new(0),
            rate: AtomicU32::new(0),
            fft: OnceLock::new(),
        })
    }

    pub(in crate::builtin) fn set_rate(&self, rate: f64) {
        self.rate.store((rate as f32).to_bits(), Ordering::Relaxed);
    }

    /// Adds a block of stereo output, summed to mono. Audio thread; no
    /// allocation or locking.
    #[inline]
    pub(in crate::builtin) fn push(&self, channels: [&[f32]; CHANNELS]) {
        let [left, right] = channels;
        let mut write = self.write.load(Ordering::Relaxed);
        for (l, r) in left.iter().zip(right) {
            let mono = (l + r) * 0.5;
            self.samples[write % SPECTRUM_HISTORY].store(mono.to_bits(), Ordering::Relaxed);
            write = write.wrapping_add(1);
        }
        self.write.store(write, Ordering::Release);
    }

    /// The newest window as log-spaced points, `x` and `y` in 0 to 1. UI
    /// thread; allocates. Empty until the processor is prepared.
    pub(in crate::builtin) fn spectrum(&self) -> CurvePoints {
        let rate = f64::from(f32::from_bits(self.rate.load(Ordering::Relaxed)));
        if rate <= 0.0 {
            return Vec::new();
        }
        let fft = self
            .fft
            .get_or_init(|| RealFftPlanner::new().plan_fft_forward(SPECTRUM_FFT));
        let write = self.write.load(Ordering::Acquire);
        let mut input = fft.make_input_vec();
        let mut window_sum = 0.0;
        for (index, sample) in input.iter_mut().enumerate() {
            let at = write.wrapping_sub(SPECTRUM_FFT).wrapping_add(index) % SPECTRUM_HISTORY;
            let hann = 0.5 - 0.5 * (2.0 * PI * index as f64 / SPECTRUM_FFT as f64).cos();
            window_sum += hann;
            *sample = f32::from_bits(self.samples[at].load(Ordering::Relaxed)) * hann as f32;
        }
        let mut bins = fft.make_output_vec();
        if fft.process(&mut input, &mut bins).is_err() {
            return Vec::new();
        }
        // A full-scale sine reads 0 dB.
        let scale = 2.0 / window_sum as f32;
        let bin_hz = rate / SPECTRUM_FFT as f64;
        let ratio = SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ;
        let edge = |point: f64| SPECTRUM_MIN_HZ * ratio.powf(point / SPECTRUM_POINTS as f64);
        (0..SPECTRUM_POINTS)
            .map(|point| {
                // The loudest bin between this point and the next, or the
                // nearest one where bins are wider than the points.
                let low = (edge(point as f64) / bin_hz).round() as usize;
                let high = ((edge(point as f64 + 1.0) / bin_hz).round() as usize).max(low + 1);
                let magnitude = bins
                    .get(low.min(bins.len())..high.min(bins.len()))
                    .unwrap_or_default()
                    .iter()
                    .map(|bin| bin.norm())
                    .fold(0.0_f32, f32::max);
                let db = DB_PER_DECADE * (magnitude * scale).max(SILENCE).log10();
                let x = (point as f32 + 0.5) / SPECTRUM_POINTS as f32;
                [x, (1.0 - db / SPECTRUM_FLOOR_DB).clamp(0.0, 1.0)]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn tone(freq: f64, amp: f32) -> Vec<f32> {
        (0..SPECTRUM_HISTORY)
            .map(|n| amp * (2.0 * PI * freq * n as f64 / RATE).sin() as f32)
            .collect()
    }

    #[test]
    fn an_unprepared_tap_has_no_spectrum() {
        assert!(SpectrumTap::new().spectrum().is_empty());
    }

    #[test]
    fn a_tone_peaks_at_its_frequency_and_full_scale_reads_the_top() {
        let tap = SpectrumTap::new();
        tap.set_rate(RATE);
        let signal = tone(1_000.0, 1.0);
        for block in signal.chunks(128) {
            tap.push([block, block]);
        }
        let points = tap.spectrum();
        assert_eq!(points.len(), SPECTRUM_POINTS);
        let peak = points
            .iter()
            .max_by(|a, b| a[1].total_cmp(&b[1]))
            .copied()
            .unwrap_or_default();
        let peak_hz =
            SPECTRUM_MIN_HZ * (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ).powf(f64::from(peak[0]));
        assert!((peak_hz / 1_000.0).log2().abs() < 0.15, "{peak_hz}");
        assert!(peak[1] > 0.97, "{}", peak[1]);
        // Far from the tone it is near the floor.
        assert!(points[2][1] < 0.3, "{}", points[2][1]);
    }
}
