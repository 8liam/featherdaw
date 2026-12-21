//! Monophonic pitch detection with the YIN method.
//!
//! The detector keeps the latest input. Every hop it takes the newest two
//! windows, computes the difference function of the older window against
//! every lag up to one window, through an FFT cross-correlation, normalises
//! it by its running mean, and takes the first dip below a threshold as the
//! period. The three differences around the dip are then recomputed exactly
//! in the time domain and a parabola through them gives the fractional
//! period.
//!
//! A detection range (`set_range`) narrows the lags searched and picks the
//! shortest window that still holds the lowest period, so a high voice is
//! followed sooner and octave errors outside the range cannot happen.
//! Transforms for every window size are planned in `allocate`.
//!
//! Everything is allocated in `allocate`; `push`, `set_range` and `set_hop`
//! only read and write buffers.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::{
    PITCH_MAX_FREQ, PITCH_MIN_FREQ, PITCH_MIN_WINDOW, PITCH_SILENCE_RMS, PITCH_THRESHOLD,
    PITCH_UNVOICED,
};

/// A detected pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::builtin) struct Pitch {
    /// Frequency in Hz.
    pub(in crate::builtin) frequency: f64,
}

/// The transforms and spectra of one window size.
struct Plan {
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
    forward_scratch: Vec<Complex<f64>>,
    inverse_scratch: Vec<Complex<f64>>,
    frame_bins: Vec<Complex<f64>>,
    head_bins: Vec<Complex<f64>>,
}

impl Plan {
    /// Plans transforms of `size` frames. Allocates.
    fn new(planner: &mut RealFftPlanner<f64>, size: usize) -> Self {
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        Self {
            forward_scratch: forward.make_scratch_vec(),
            inverse_scratch: inverse.make_scratch_vec(),
            frame_bins: forward.make_output_vec(),
            head_bins: forward.make_output_vec(),
            forward,
            inverse,
        }
    }
}

/// A sliding YIN detector for one mono signal.
#[derive(Default)]
pub(in crate::builtin) struct PitchDetector {
    rate: f64,
    /// Integration window and longest lag, in frames.
    window: usize,
    /// Frames between analyses.
    hop: usize,
    /// Shortest lag looked at.
    min_lag: usize,
    /// Longest lag looked at, at most `window - 2`.
    max_lag: usize,
    /// The latest input, oldest at `write`. Two of the widest windows long.
    history: Vec<f64>,
    write: usize,
    /// Frames pushed since the last analysis.
    since: usize,
    /// Frames pushed since `clear`, up to the history length.
    filled: usize,
    /// One plan per window size, smallest first, each double the last.
    plans: Vec<Plan>,
    /// Index of the plan for `window`.
    plan: usize,
    /// The newest `2 * window` frames in time order.
    frame: Vec<f64>,
    /// The older window, zero padded.
    head: Vec<f64>,
    correlation: Vec<f64>,
    /// Running sums of squares of `frame`.
    energy: Vec<f64>,
    /// Normalised difference by lag.
    difference: Vec<f64>,
    latest: Option<Pitch>,
}

/// The power-of-two window that holds one period of `low` Hz.
fn window_for(sample_rate: f64, low: f64) -> usize {
    ((sample_rate / low).ceil() as usize).next_power_of_two()
}

impl PitchDetector {
    /// Sizes the detector for `sample_rate`, analysing every `hop` frames,
    /// over the full pitch range. Allocates.
    pub(in crate::builtin) fn allocate(&mut self, sample_rate: f64, hop: usize) {
        self.rate = sample_rate;
        self.hop = hop.max(1);
        let widest = window_for(sample_rate, PITCH_MIN_FREQ);
        let mut planner = RealFftPlanner::<f64>::new();
        self.plans.clear();
        let mut window = PITCH_MIN_WINDOW.min(widest);
        while window <= widest {
            self.plans.push(Plan::new(&mut planner, 2 * window));
            window *= 2;
        }
        let size = 2 * widest;
        self.history = vec![0.0; size];
        self.frame = vec![0.0; size];
        self.head = vec![0.0; size];
        self.correlation = vec![0.0; size];
        self.energy = vec![0.0; size + 1];
        self.difference = vec![0.0; widest];
        self.set_range(PITCH_MIN_FREQ, PITCH_MAX_FREQ);
        self.clear();
    }

    /// Looks only for pitches from `low` to `high` Hz, inside the full
    /// range, with the shortest window that holds the period of `low`.
    /// Never allocates.
    pub(in crate::builtin) fn set_range(&mut self, low: f64, high: f64) {
        if self.plans.is_empty() {
            return;
        }
        let low = low.clamp(PITCH_MIN_FREQ, PITCH_MAX_FREQ);
        let high = high.clamp(low, PITCH_MAX_FREQ);
        let wanted = window_for(self.rate, low);
        let mut plan = 0;
        let mut window = PITCH_MIN_WINDOW.min(window_for(self.rate, PITCH_MIN_FREQ));
        while window < wanted && plan + 1 < self.plans.len() {
            plan += 1;
            window *= 2;
        }
        self.plan = plan;
        self.window = window;
        self.min_lag = ((self.rate / high).floor() as usize).max(2);
        self.max_lag = ((self.rate / low).ceil() as usize).clamp(self.min_lag, window - 2);
    }

    /// Sets the frames between analyses. Never allocates.
    pub(in crate::builtin) fn set_hop(&mut self, hop: usize) {
        self.hop = hop.max(1);
        self.since = self.since.min(self.hop - 1);
    }

    /// Frames of input one analysis reads, newest last.
    pub(in crate::builtin) fn span(&self) -> usize {
        2 * self.window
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
        self.latest = if self.filled >= self.span() {
            self.analyse()
        } else {
            None
        };
        true
    }

    fn analyse(&mut self) -> Option<Pitch> {
        let window = self.window;
        let size = 2 * window;
        // The newest `size` frames end just before `write`.
        let length = self.history.len();
        let start = (self.write + length - size) % length;
        let first = (length - start).min(size);
        self.frame[..first].copy_from_slice(&self.history[start..start + first]);
        self.frame[first..size].copy_from_slice(&self.history[..size - first]);
        self.energy[0] = 0.0;
        for index in 0..size {
            let sample = self.frame[index];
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
        let Some(plan) = self.plans.get_mut(self.plan) else {
            return;
        };
        let window = self.window;
        let size = 2 * window;
        let head = &mut self.head[..size];
        head[..window].copy_from_slice(&self.frame[..window]);
        head[window..].fill(0.0);
        // Both transforms take their input as scratch, so copy the frame.
        let correlation = &mut self.correlation[..size];
        correlation.copy_from_slice(&self.frame[..size]);
        // The lengths come from the same plan, so the transforms cannot fail.
        let _ = plan.forward.process_with_scratch(
            correlation,
            &mut plan.frame_bins,
            &mut plan.forward_scratch,
        );
        let _ =
            plan.forward
                .process_with_scratch(head, &mut plan.head_bins, &mut plan.forward_scratch);
        for (frame, head) in plan.frame_bins.iter_mut().zip(&plan.head_bins) {
            *frame *= head.conj();
        }
        let last = plan.frame_bins.len() - 1;
        plan.frame_bins[0].im = 0.0;
        plan.frame_bins[last].im = 0.0;
        let _ = plan.inverse.process_with_scratch(
            &mut plan.frame_bins,
            correlation,
            &mut plan.inverse_scratch,
        );
        let scale = 1.0 / size as f64;
        for value in correlation {
            *value *= scale;
        }
    }

    /// The lag of the first dip below the threshold, followed down to its
    /// bottom, or of the deepest dip if it is still clear enough.
    fn dip(&self) -> Option<usize> {
        let last = self.max_lag;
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
