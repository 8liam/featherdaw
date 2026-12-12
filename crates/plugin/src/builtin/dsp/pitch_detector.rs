//! Monophonic pitch detection with the YIN method.
//!
//! The detector keeps the last two windows of input. Every hop it computes
//! the difference function of the older window against every lag up to one
//! window, through an FFT cross-correlation, normalises it by its running
//! mean, and takes the first dip below a threshold as the period. The three
//! differences around the dip are then recomputed exactly in the time domain
//! and a parabola through them gives the fractional period.
//!
//! Everything is allocated in `allocate`; `push` only reads and writes
//! buffers.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::{
    PITCH_MAX_FREQ, PITCH_MIN_FREQ, PITCH_SILENCE_RMS, PITCH_THRESHOLD, PITCH_UNVOICED,
};

/// A detected pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::builtin) struct Pitch {
    /// Frequency in Hz.
    pub(in crate::builtin) frequency: f64,
}

/// A sliding YIN detector for one mono signal.
pub(in crate::builtin) struct PitchDetector {
    rate: f64,
    /// Integration window and longest lag, in frames.
    window: usize,
    /// Frames between analyses.
    hop: usize,
    /// Shortest lag looked at.
    min_lag: usize,
    /// The last `2 * window` frames, oldest at `write`.
    history: Vec<f64>,
    write: usize,
    /// Frames pushed since the last analysis.
    since: usize,
    /// Frames pushed since `clear`, up to the history length.
    filled: usize,
    forward: Option<Arc<dyn RealToComplex<f64>>>,
    inverse: Option<Arc<dyn ComplexToReal<f64>>>,
    forward_scratch: Vec<Complex<f64>>,
    inverse_scratch: Vec<Complex<f64>>,
    /// The history in time order.
    frame: Vec<f64>,
    /// The older window, zero padded.
    head: Vec<f64>,
    frame_bins: Vec<Complex<f64>>,
    head_bins: Vec<Complex<f64>>,
    correlation: Vec<f64>,
    /// Running sums of squares of `frame`.
    energy: Vec<f64>,
    /// Normalised difference by lag.
    difference: Vec<f64>,
    latest: Option<Pitch>,
}

impl Default for PitchDetector {
    fn default() -> Self {
        Self {
            rate: 0.0,
            window: 0,
            hop: 1,
            min_lag: 1,
            history: Vec::new(),
            write: 0,
            since: 0,
            filled: 0,
            forward: None,
            inverse: None,
            forward_scratch: Vec::new(),
            inverse_scratch: Vec::new(),
            frame: Vec::new(),
            head: Vec::new(),
            frame_bins: Vec::new(),
            head_bins: Vec::new(),
            correlation: Vec::new(),
            energy: Vec::new(),
            difference: Vec::new(),
            latest: None,
        }
    }
}

impl PitchDetector {
    /// Sizes the detector for `sample_rate`, analysing every `hop` frames.
    /// Allocates.
    pub(in crate::builtin) fn allocate(&mut self, sample_rate: f64, hop: usize) {
        self.rate = sample_rate;
        self.window = ((sample_rate / PITCH_MIN_FREQ).ceil() as usize).next_power_of_two();
        self.hop = hop.max(1);
        self.min_lag = ((sample_rate / PITCH_MAX_FREQ).floor() as usize).max(2);
        let size = 2 * self.window;
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        self.forward_scratch = forward.make_scratch_vec();
        self.inverse_scratch = inverse.make_scratch_vec();
        self.frame_bins = forward.make_output_vec();
        self.head_bins = forward.make_output_vec();
        self.forward = Some(forward);
        self.inverse = Some(inverse);
        self.history = vec![0.0; size];
        self.frame = vec![0.0; size];
        self.head = vec![0.0; size];
        self.correlation = vec![0.0; size];
        self.energy = vec![0.0; size + 1];
        self.difference = vec![0.0; self.window];
        self.clear();
    }

    /// Forgets the input and the last pitch.
    pub(in crate::builtin) fn clear(&mut self) {
        self.history.fill(0.0);
        self.write = 0;
        self.since = 0;
        self.filled = 0;
        self.latest = None;
    }

    /// The pitch found by the last analysis, if the input had one.
    pub(in crate::builtin) fn latest(&self) -> Option<Pitch> {
        self.latest
    }

    /// Adds a frame. Returns true when it completed a hop and `latest` was
    /// updated.
    pub(in crate::builtin) fn push(&mut self, sample: f32) -> bool {
        let length = self.history.len();
        if length == 0 {
            return false;
        }
        self.history[self.write] = f64::from(sample);
        self.write = (self.write + 1) % length;
        self.filled = (self.filled + 1).min(length);
        self.since += 1;
        if self.since < self.hop {
            return false;
        }
        self.since = 0;
        self.latest = if self.filled == length {
            self.analyse()
        } else {
            None
        };
        true
    }

    fn analyse(&mut self) -> Option<Pitch> {
        let window = self.window;
        let size = 2 * window;
        let (older, newer) = self.history.split_at(self.write);
        self.frame[..newer.len()].copy_from_slice(newer);
        self.frame[newer.len()..].copy_from_slice(older);
        self.energy[0] = 0.0;
        for (index, sample) in self.frame.iter().enumerate() {
            self.energy[index + 1] = self.energy[index] + sample * sample;
        }
        let recent = (self.energy[size] - self.energy[window]) / window as f64;
        if recent.sqrt() < PITCH_SILENCE_RMS {
            return None;
        }
        self.correlate();
        // d(lag) = sum x[j]^2 + sum x[j + lag]^2 - 2 sum x[j] x[j + lag].
        let base = self.energy[window];
        let mut running = 0.0;
        self.difference[0] = 1.0;
        for lag in 1..window {
            let lagged = self.energy[lag + window] - self.energy[lag];
            let raw = (base + lagged - 2.0 * self.correlation[lag]).max(0.0);
            running += raw;
            self.difference[lag] = if running > 0.0 {
                raw * lag as f64 / running
            } else {
                1.0
            };
        }
        let lag = self.dip()?;
        let period = lag as f64 + self.refine(lag);
        Some(Pitch {
            frequency: self.rate / period,
        })
    }

    /// Fills `correlation[lag]` with the sum of `x[j] * x[j + lag]` over the
    /// older window.
    fn correlate(&mut self) {
        let (Some(forward), Some(inverse)) = (&self.forward, &self.inverse) else {
            return;
        };
        let window = self.window;
        self.head[..window].copy_from_slice(&self.frame[..window]);
        self.head[window..].fill(0.0);
        // Both transforms take their input as scratch, so copy the frame.
        self.correlation.copy_from_slice(&self.frame);
        // The lengths come from the same plan, so the transforms cannot fail.
        let _ = forward.process_with_scratch(
            &mut self.correlation,
            &mut self.frame_bins,
            &mut self.forward_scratch,
        );
        let _ = forward.process_with_scratch(
            &mut self.head,
            &mut self.head_bins,
            &mut self.forward_scratch,
        );
        for (frame, head) in self.frame_bins.iter_mut().zip(&self.head_bins) {
            *frame *= head.conj();
        }
        let last = self.frame_bins.len() - 1;
        self.frame_bins[0].im = 0.0;
        self.frame_bins[last].im = 0.0;
        let _ = inverse.process_with_scratch(
            &mut self.frame_bins,
            &mut self.correlation,
            &mut self.inverse_scratch,
        );
        let scale = 1.0 / (2 * window) as f64;
        for value in &mut self.correlation {
            *value *= scale;
        }
    }

    /// The lag of the first dip below the threshold, followed down to its
    /// bottom, or of the deepest dip if it is still clear enough.
    fn dip(&self) -> Option<usize> {
        let last = self.window - 2;
        let mut lag = self.min_lag;
        while lag <= last {
            if self.difference[lag] < PITCH_THRESHOLD {
                while lag < last && self.difference[lag + 1] < self.difference[lag] {
                    lag += 1;
                }
                return Some(lag);
            }
            lag += 1;
        }
        let (best, value) = (self.min_lag..=last)
            .map(|lag| (lag, self.difference[lag]))
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        (value < PITCH_UNVOICED).then_some(best)
    }

    /// The fractional offset of the true minimum from `lag`, from a parabola
    /// through the exact differences at `lag - 1`, `lag` and `lag + 1`.
    fn refine(&self, lag: usize) -> f64 {
        let [before, at, after] = [lag - 1, lag, lag + 1].map(|lag| self.exact(lag));
        let curve = before - 2.0 * at + after;
        if curve <= 0.0 {
            return 0.0;
        }
        (0.5 * (before - after) / curve).clamp(-0.5, 0.5)
    }

    /// The difference at `lag`, summed directly.
    fn exact(&self, lag: usize) -> f64 {
        let window = self.window;
        self.frame[..window]
            .iter()
            .zip(&self.frame[lag..lag + window])
            .map(|(a, b)| (a - b) * (a - b))
            .sum()
    }
}
