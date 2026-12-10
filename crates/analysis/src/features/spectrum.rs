//! Short-time Fourier transform that streams magnitude frames to a callback.

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use super::types::FrameLayout;
use crate::config::EPSILON;
use crate::error::AnalysisError;

impl FrameLayout {
    /// Window of about `secs` rounded up to a power of two, hop `size / hop_fraction`.
    pub fn for_duration(sample_rate: u32, secs: f32, hop_fraction: usize) -> FrameLayout {
        let target = (sample_rate as f32 * secs).ceil().max(2.0) as usize;
        let size = target.next_power_of_two();
        FrameLayout {
            size,
            hop: (size / hop_fraction.max(1)).max(1),
        }
    }

    /// Centre frequency of `bin` in Hz.
    pub fn bin_hz(self, bin: usize, sample_rate: u32) -> f32 {
        bin as f32 * sample_rate as f32 / self.size as f32
    }

    /// Seconds between frames.
    pub fn hop_secs(self, sample_rate: u32) -> f32 {
        self.hop as f32 / sample_rate as f32
    }
}

/// Runs a Hann-windowed STFT and hands each frame's magnitudes to `visit`.
///
/// Magnitudes are scaled to amplitude units: a full-scale sine centred on a
/// bin reads about 1.0.
///
/// Frame `i` is centred on sample `i * hop`, with zeros outside the audio,
/// so a transient at time zero is not lost under the window taper. Frames
/// continue while their centre lies inside the audio; empty audio still
/// yields one frame.
pub(crate) fn for_each_frame(
    samples: &[f32],
    layout: FrameLayout,
    mut visit: impl FnMut(&[f32]),
) -> Result<(), AnalysisError> {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(layout.size);
    let window = hann(layout.size);
    let mut input = fft.make_input_vec();
    let mut output: Vec<Complex<f32>> = fft.make_output_vec();
    let mut magnitudes = vec![0.0; output.len()];
    let scale = 2.0 / window.iter().sum::<f32>().max(EPSILON);
    let half = layout.size / 2;
    let mut centre = 0;
    loop {
        for (index, slot) in input.iter_mut().enumerate() {
            let sample = (centre + index)
                .checked_sub(half)
                .and_then(|position| samples.get(position))
                .copied()
                .unwrap_or(0.0);
            *slot = sample * window[index];
        }
        fft.process(&mut input, &mut output)
            .map_err(|error| AnalysisError::Fft(error.to_string()))?;
        for (magnitude, bin) in magnitudes.iter_mut().zip(&output) {
            *magnitude = bin.norm() * scale;
        }
        visit(&magnitudes);
        centre += layout.hop;
        if centre >= samples.len() {
            return Ok(());
        }
    }
}

fn hann(size: usize) -> Vec<f32> {
    let denominator = size.max(2) as f32;
    (0..size)
        .map(|index| {
            let phase = std::f32::consts::TAU * index as f32 / denominator;
            0.5 - 0.5 * phase.cos()
        })
        .collect()
}
