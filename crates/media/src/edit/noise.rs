//! Noise reduction by spectral subtraction with a learned noise profile.

use std::sync::Arc;
use std::thread;

use realfft::num_complex::Complex32;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::{
    DB_PER_DECADE, NOISE_FLOOR_DB, NOISE_HOP, NOISE_OVERSUBTRACTION, NOISE_RELEASE, NOISE_WINDOW,
};
use super::types::FrameRange;

/// The mean power of each frequency bin of some noise, one list per channel.
#[derive(Debug, Clone, PartialEq)]
pub struct NoiseProfile {
    power: Vec<Vec<f32>>,
}

/// Transforms and buffers for one channel. The window is applied before the
/// forward and after the inverse transform.
struct Stft {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    window: Vec<f32>,
    frame: Vec<f32>,
    spectrum: Vec<Complex32>,
    forward_scratch: Vec<Complex32>,
    inverse_scratch: Vec<Complex32>,
}

impl Stft {
    fn new() -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(NOISE_WINDOW);
        let inverse = planner.plan_fft_inverse(NOISE_WINDOW);
        // Periodic Hann.
        let window = (0..NOISE_WINDOW)
            .map(|index| {
                let phase = std::f32::consts::TAU * index as f32 / NOISE_WINDOW as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        Self {
            window,
            frame: forward.make_input_vec(),
            spectrum: forward.make_output_vec(),
            forward_scratch: forward.make_scratch_vec(),
            inverse_scratch: inverse.make_scratch_vec(),
            forward,
            inverse,
        }
    }

    /// Transforms the window that starts at `start`, which may lie before
    /// or past the audio; frames outside it are silent.
    fn analyze(&mut self, plane: &[f32], start: isize) {
        for (index, (slot, gain)) in self.frame.iter_mut().zip(&self.window).enumerate() {
            let sample = start
                .checked_add_unsigned(index)
                .and_then(|at| usize::try_from(at).ok())
                .and_then(|at| plane.get(at))
                .copied()
                .unwrap_or(0.0);
            *slot = sample * gain;
        }
        // The buffers come from the plan, so the lengths always match.
        let transformed = self.forward.process_with_scratch(
            &mut self.frame,
            &mut self.spectrum,
            &mut self.forward_scratch,
        );
        debug_assert!(transformed.is_ok());
    }

    /// Turns the spectrum back into `frame`, windowed again.
    fn synthesize(&mut self) {
        // The imaginary parts at 0 Hz and Nyquist are zero up to rounding;
        // the inverse refuses anything else.
        if let Some(first) = self.spectrum.first_mut() {
            first.im = 0.0;
        }
        if let Some(last) = self.spectrum.last_mut() {
            last.im = 0.0;
        }
        let transformed = self.inverse.process_with_scratch(
            &mut self.spectrum,
            &mut self.frame,
            &mut self.inverse_scratch,
        );
        debug_assert!(transformed.is_ok());
        for (sample, gain) in self.frame.iter_mut().zip(&self.window) {
            *sample *= gain;
        }
    }
}

impl NoiseProfile {
    /// Learns the noise in `range` of `planes`. The range must hold at
    /// least one window.
    pub(super) fn learn(planes: &[Vec<f32>], range: FrameRange) -> Self {
        let mut stft = Stft::new();
        let power = planes
            .iter()
            .map(|plane| {
                let noise = plane.get(range.start..range.end).unwrap_or(&[]);
                let last = noise.len().saturating_sub(NOISE_WINDOW);
                let mut power = vec![0.0_f32; stft.spectrum.len()];
                let mut windows = 0;
                for start in (0..=last).step_by(NOISE_HOP) {
                    stft.analyze(noise, start as isize);
                    for (sum, bin) in power.iter_mut().zip(&stft.spectrum) {
                        *sum += bin.norm_sqr();
                    }
                    windows += 1;
                }
                let scale = 1.0 / windows as f32;
                power.iter_mut().for_each(|bin| *bin *= scale);
                power
            })
            .collect();
        Self { power }
    }

    /// Lowers this noise in `range` of `planes`, each channel on its own
    /// thread.
    pub(super) fn reduce(&self, planes: &mut [Vec<f32>], range: FrameRange, amount: f32) {
        thread::scope(|scope| {
            for (channel, plane) in planes.iter_mut().enumerate() {
                // A profile learned from fewer channels covers the rest.
                let Some(noise) = self.power.get(channel).or(self.power.last()) else {
                    continue;
                };
                scope.spawn(move || {
                    let cleaned = clean(plane, range, noise, amount);
                    if let Some(part) = plane.get_mut(range.start..range.end) {
                        part.copy_from_slice(&cleaned);
                    }
                });
            }
        });
    }
}

/// `range` of `plane` with `noise` subtracted. Windows reach past both ends
/// of the range, so the audio around it steers the first and last frames.
fn clean(plane: &[f32], range: FrameRange, noise: &[f32], amount: f32) -> Vec<f32> {
    let floor = 10.0_f32.powf(-NOISE_FLOOR_DB * amount / DB_PER_DECADE);
    let mut stft = Stft::new();
    // The squared windows of all overlapping hops add up to a constant, and
    // the inverse transform scales by the window length.
    let overlap: f32 = stft.window.iter().map(|gain| gain * gain).sum::<f32>() / NOISE_HOP as f32;
    let scale = 1.0 / (overlap * NOISE_WINDOW as f32);
    let mut output = vec![0.0_f32; range.len()];
    let mut gains = vec![floor; noise.len()];
    let lead = NOISE_WINDOW - NOISE_HOP;
    for hop in (0..range.len() + lead).step_by(NOISE_HOP) {
        // Position of this window relative to the start of the range.
        let offset = hop as isize - lead as isize;
        stft.analyze(plane, range.start as isize + offset);
        for ((bin, gain), noise) in stft.spectrum.iter_mut().zip(&mut gains).zip(noise) {
            let power = bin.norm_sqr();
            let kept = if power > 0.0 {
                (1.0 - NOISE_OVERSUBTRACTION * noise / power)
                    .max(0.0)
                    .sqrt()
            } else {
                0.0
            };
            *gain = kept.max(*gain * NOISE_RELEASE).max(floor);
            *bin *= *gain;
        }
        stft.synthesize();
        let skipped = offset.min(0).unsigned_abs();
        let first = offset.max(0) as usize;
        let Some(target) = output.get_mut(first..) else {
            break;
        };
        for (sum, sample) in target.iter_mut().zip(stft.frame.iter().skip(skipped)) {
            *sum += sample * scale;
        }
    }
    output
}
