//! Spectrum analysis on the UI thread.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

use super::config::{DB_PER_DECADE, FFT_SIZE, SILENCE_DB, SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ};

/// A Hann-windowed FFT that sums its bins into log-spaced bands. Keep one
/// per display; it reuses its buffers.
pub struct SpectrumAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
}

impl Default for SpectrumAnalyzer {
    fn default() -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| {
                let phase = std::f32::consts::TAU * i as f32 / FFT_SIZE as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        let input = fft.make_input_vec();
        let output = fft.make_output_vec();
        Self {
            fft,
            window,
            input,
            output,
        }
    }
}

impl SpectrumAnalyzer {
    /// Frames one analysis reads.
    pub fn size(&self) -> usize {
        FFT_SIZE
    }

    /// The level of each of `bands` log-spaced bands from 20 Hz to 20 kHz
    /// (or Nyquist), in dBFS, into `out`. A sine at full scale reads about
    /// 0 dB. `samples` shorter than the FFT are padded with silence.
    pub fn analyze(&mut self, samples: &[f32], sample_rate: u32, bands: usize, out: &mut Vec<f32>) {
        out.clear();
        if bands == 0 || sample_rate == 0 {
            return;
        }
        let pad = FFT_SIZE.saturating_sub(samples.len());
        let tail = samples
            .get(samples.len().saturating_sub(FFT_SIZE)..)
            .unwrap_or(&[]);
        for (index, slot) in self.input.iter_mut().enumerate() {
            let sample = index
                .checked_sub(pad)
                .and_then(|at| tail.get(at))
                .copied()
                .unwrap_or(0.0);
            *slot = sample * self.window.get(index).copied().unwrap_or(0.0);
        }
        if self.fft.process(&mut self.input, &mut self.output).is_err() {
            out.resize(bands, SILENCE_DB);
            return;
        }
        // The Hann window halves a sine's amplitude; a one-sided bin holds half.
        let scale = 4.0 / FFT_SIZE as f32;
        let nyquist = f64::from(sample_rate) / 2.0;
        let top = SPECTRUM_MAX_HZ.min(nyquist);
        let ratio = (top / SPECTRUM_MIN_HZ).max(1.0);
        let bin_hz = f64::from(sample_rate) / FFT_SIZE as f64;
        let last_bin = self.output.len().saturating_sub(1);
        for band in 0..bands {
            let low = SPECTRUM_MIN_HZ * ratio.powf(band as f64 / bands as f64);
            let high = SPECTRUM_MIN_HZ * ratio.powf((band + 1) as f64 / bands as f64);
            let first = ((low / bin_hz).floor() as usize).min(last_bin);
            let last = ((high / bin_hz).ceil() as usize).clamp(first, last_bin);
            let magnitude = self
                .output
                .get(first..=last)
                .unwrap_or(&[])
                .iter()
                .map(|bin| bin.norm() * scale)
                .fold(0.0_f32, f32::max);
            out.push(to_db(magnitude));
        }
    }
}

/// `amplitude` in dBFS, floored at silence.
pub(crate) fn to_db(amplitude: f32) -> f32 {
    if amplitude > 0.0 {
        (DB_PER_DECADE * amplitude.log10()).max(SILENCE_DB)
    } else {
        SILENCE_DB
    }
}
