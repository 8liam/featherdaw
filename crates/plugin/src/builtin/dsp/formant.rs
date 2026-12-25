//! Moves the spectral envelope (the formants) of a stereo signal without
//! moving its harmonics.
//!
//! A short-time Fourier transform runs with a Hann window at a quarter-frame
//! hop. For each frame the envelope is estimated by cepstral smoothing: the
//! log magnitude is turned into a cepstrum, everything above a short
//! quefrency (the pitch harmonics) is cut, and the rest is turned back.
//! Plain smoothing sags into the valleys between harmonics, so it is
//! repeated a few times with the log spectrum raised to the envelope where
//! it fell below, which lifts the envelope onto the harmonic peaks. Each
//! bin is then scaled by the envelope at `warp` times its frequency over the
//! envelope at its own, which moves the envelope down by `warp` (up by
//! `1 / warp`). A warp of one passes the signal unchanged after the latency.
//!
//! A tilt bends the warp below `FORMANT_TILT_PIVOT_HZ`: there the source
//! frequency is also scaled by `(f / pivot) ^ tilt`, so a negative tilt
//! pulls the low formants down further while the ones above the pivot move
//! by `warp` alone.
//!
//! Everything is allocated in `allocate`; `tick` only reads and writes
//! buffers.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::{
    FORMANT_ADAPTIVE_FRACTION, FORMANT_ADAPTIVE_MAX_SECONDS, FORMANT_ENVELOPE_PASSES,
    FORMANT_FRAME_SECONDS, FORMANT_LIFTER_SECONDS, FORMANT_LOG_FLOOR, FORMANT_MAX_LOG_GAIN,
    FORMANT_MAX_PITCH_HZ, FORMANT_MIN_PITCH_HZ, FORMANT_OVERLAP, FORMANT_TILT_PIVOT_HZ,
    FORMANT_UNITY, FORMANT_VOICED_CEPSTRUM, PI,
};
use crate::config::CHANNELS;

/// The transforms and window of one frame size. They only depend on the size,
/// so every warp of that size shares them.
struct Plan {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    window: Vec<f32>,
}

impl Plan {
    fn new(size: usize) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        Self {
            forward: planner.plan_fft_forward(size),
            inverse: planner.plan_fft_inverse(size),
            window: (0..size)
                .map(|index| (0.5 - 0.5 * (2.0 * PI * index as f64 / size as f64).cos()) as f32)
                .collect(),
        }
    }

    /// The plan for `size`, made on first use and kept, since sizes are the
    /// few powers of two that sample rates ask for. Locks and allocates.
    fn shared(size: usize) -> Arc<Self> {
        static PLANS: Mutex<BTreeMap<usize, Arc<Plan>>> = Mutex::new(BTreeMap::new());
        let mut plans = PLANS.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            plans
                .entry(size)
                .or_insert_with(|| Arc::new(Self::new(size))),
        )
    }
}

/// Input and output queues of one channel.
#[derive(Default)]
struct Queues {
    input: Vec<f32>,
    output: Vec<f32>,
    sum: Vec<f32>,
}

/// A stereo spectral-envelope warp.
#[derive(Default)]
pub(in crate::builtin) struct FormantWarp {
    size: usize,
    hop: usize,
    /// Highest quefrency kept as envelope, in frames.
    lifter: usize,
    /// Whether each frame's lifter follows its detected pitch period.
    adaptive: bool,
    /// Shortest and longest pitch period looked for, in frames.
    periods: (usize, usize),
    /// Longest lifter an adaptive frame may use, in frames.
    max_lifter: usize,
    /// The lifter of the frame being estimated.
    frame_lifter: usize,
    /// Bin of `FORMANT_TILT_PIVOT_HZ`, at least one.
    pivot: f32,
    /// Next queue position; frames run when it reaches `size`.
    rover: usize,
    plan: Option<Arc<Plan>>,
    forward_scratch: Vec<Complex<f32>>,
    inverse_scratch: Vec<Complex<f32>>,
    time: Vec<f32>,
    bins: Vec<Complex<f32>>,
    spare: Vec<Complex<f32>>,
    envelope: Vec<f32>,
    /// Log magnitude, raised towards the envelope while estimating it.
    log: Vec<f32>,
    channels: [Queues; CHANNELS],
}

impl FormantWarp {
    /// Sizes the transform for `sample_rate`. Allocates.
    pub(in crate::builtin) fn allocate(&mut self, sample_rate: f64) {
        self.allocate_frame(sample_rate, FORMANT_FRAME_SECONDS);
    }

    /// Sizes the transform frame to about `frame_seconds`, rounded up to a
    /// power of two. Shorter frames cut the latency and blur the envelope.
    /// Allocates.
    pub(in crate::builtin) fn allocate_frame(&mut self, sample_rate: f64, frame_seconds: f64) {
        self.allocate_with(sample_rate, frame_seconds, false);
    }

    /// `allocate_frame` with a lifter that follows the pitch. Each frame
    /// looks for its pitch period as the highest cepstral peak between
    /// `FORMANT_MAX_PITCH_HZ` and `FORMANT_MIN_PITCH_HZ` (and below half the
    /// frame). A clear peak sets the lifter to `FORMANT_ADAPTIVE_FRACTION`
    /// of the period, between the fixed lifter and
    /// `FORMANT_ADAPTIVE_MAX_SECONDS`, so the envelope resolves the narrow
    /// first formant of a low voice without letting a high voice's
    /// harmonics leak in. Frames with no clear pitch keep the fixed lifter.
    /// Allocates.
    pub(in crate::builtin) fn allocate_adaptive(&mut self, sample_rate: f64, frame_seconds: f64) {
        self.allocate_with(sample_rate, frame_seconds, true);
    }

    fn allocate_with(&mut self, sample_rate: f64, frame_seconds: f64, adaptive: bool) {
        let size = ((sample_rate * frame_seconds).round() as usize)
            .next_power_of_two()
            .max(FORMANT_OVERLAP * 2);
        self.size = size;
        self.hop = size / FORMANT_OVERLAP;
        let frames = |seconds: f64| (sample_rate * seconds).round() as usize;
        self.lifter = frames(FORMANT_LIFTER_SECONDS).clamp(1, size / 4);
        self.adaptive = adaptive;
        self.periods = (
            frames(1.0 / FORMANT_MAX_PITCH_HZ).max(1),
            frames(1.0 / FORMANT_MIN_PITCH_HZ).min(size / 2 - 1),
        );
        self.max_lifter = frames(FORMANT_ADAPTIVE_MAX_SECONDS).clamp(self.lifter, size / 4);
        self.frame_lifter = self.lifter;
        self.pivot = ((FORMANT_TILT_PIVOT_HZ * size as f64 / sample_rate) as f32).max(1.0);
        let plan = Plan::shared(size);
        self.forward_scratch = plan.forward.make_scratch_vec();
        self.inverse_scratch = plan.inverse.make_scratch_vec();
        self.bins = plan.forward.make_output_vec();
        self.spare = plan.forward.make_output_vec();
        self.plan = Some(plan);
        self.time = vec![0.0; size];
        self.envelope = vec![0.0; size / 2 + 1];
        self.log = vec![0.0; size / 2 + 1];
        for channel in &mut self.channels {
            channel.input = vec![0.0; size];
            channel.output = vec![0.0; size];
            channel.sum = vec![0.0; size];
        }
        self.reset();
    }

    pub(in crate::builtin) fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.input.fill(0.0);
            channel.output.fill(0.0);
            channel.sum.fill(0.0);
        }
        self.rover = self.start();
    }

    /// Frames between input and output: a frame waits for a full transform
    /// frame of overlaps before it is complete.
    pub(in crate::builtin) fn latency(&self) -> usize {
        self.size
    }

    /// Queue position where each hop of input starts.
    fn start(&self) -> usize {
        self.size - self.hop
    }

    /// Takes one stereo frame and returns the frame `latency` frames back,
    /// with its envelope moved by `warp` as of the transform frame it fell in.
    pub(in crate::builtin) fn tick(
        &mut self,
        input: [f32; CHANNELS],
        warp: f64,
    ) -> [f32; CHANNELS] {
        self.tick_tilted(input, warp, 0.0)
    }

    /// `tick` with the warp bent below the pivot by `tilt` (see the module
    /// notes). A tilt of zero is a plain `tick`.
    pub(in crate::builtin) fn tick_tilted(
        &mut self,
        input: [f32; CHANNELS],
        warp: f64,
        tilt: f32,
    ) -> [f32; CHANNELS] {
        self.step(input, [warp; CHANNELS], tilt, false)
    }

    /// `tick` with a warp for each channel, for two unrelated mono signals.
    /// Each keeps its level: a warp that leaves the harmonics under a quiet
    /// part of the envelope would otherwise lose most of it.
    pub(in crate::builtin) fn tick_each(
        &mut self,
        input: [f32; CHANNELS],
        warps: [f64; CHANNELS],
    ) -> [f32; CHANNELS] {
        self.step(input, warps, 0.0, true)
    }

    fn step(
        &mut self,
        input: [f32; CHANNELS],
        warps: [f64; CHANNELS],
        tilt: f32,
        keep_level: bool,
    ) -> [f32; CHANNELS] {
        if self.size == 0 {
            return input;
        }
        let start = self.start();
        let mut out = [0.0; CHANNELS];
        for ((channel, sample), out) in self.channels.iter_mut().zip(input).zip(&mut out) {
            channel.input[self.rover] = sample;
            *out = channel.output[self.rover - start];
        }
        self.rover += 1;
        if self.rover >= self.size {
            self.rover = start;
            for (index, warp) in warps.into_iter().enumerate() {
                self.frame(index, warp, tilt, keep_level);
            }
        }
        out
    }

    /// Transforms the queued input of one channel, warps it and adds it to
    /// the output.
    fn frame(&mut self, index: usize, warp: f64, tilt: f32, keep_level: bool) {
        let Some(plan) = self.plan.clone() else {
            return;
        };
        let (forward, inverse) = (plan.forward.as_ref(), plan.inverse.as_ref());
        let (size, hop) = (self.size, self.hop);
        for ((time, sample), weight) in self
            .time
            .iter_mut()
            .zip(&self.channels[index].input)
            .zip(&plan.window)
        {
            *time = sample * weight;
        }
        // The lengths come from the same plan, so the transforms cannot fail.
        let _ =
            forward.process_with_scratch(&mut self.time, &mut self.bins, &mut self.forward_scratch);
        if (warp - 1.0).abs() > FORMANT_UNITY || f64::from(tilt.abs()) > FORMANT_UNITY {
            self.estimate_envelope(forward, inverse);
            let before = if keep_level { self.energy() } else { 0.0 };
            self.apply_warp(warp as f32, tilt);
            let after = if keep_level { self.energy() } else { 0.0 };
            if after > 0.0 {
                let limit = FORMANT_MAX_LOG_GAIN.exp();
                let gain = (before / after).sqrt().min(limit);
                for bin in &mut self.bins {
                    *bin *= gain;
                }
            }
        }
        let last = self.bins.len() - 1;
        self.bins[0].im = 0.0;
        self.bins[last].im = 0.0;
        let _ =
            inverse.process_with_scratch(&mut self.bins, &mut self.time, &mut self.inverse_scratch);
        // Hann analysis and synthesis at a quarter hop sum to 3/2.
        let gain = 2.0 / (3.0 * size as f32);
        let channel = &mut self.channels[index];
        for ((sum, time), weight) in channel.sum.iter_mut().zip(&self.time).zip(&plan.window) {
            *sum += time * weight * gain;
        }
        channel.output[..hop].copy_from_slice(&channel.sum[..hop]);
        channel.sum.copy_within(hop.., 0);
        channel.sum[size - hop..].fill(0.0);
        channel.input.copy_within(hop.., 0);
    }

    /// Fills `envelope` with the natural-log envelope of `bins`.
    fn estimate_envelope(
        &mut self,
        forward: &dyn RealToComplex<f32>,
        inverse: &dyn ComplexToReal<f32>,
    ) {
        for (log, bin) in self.log.iter_mut().zip(&self.bins) {
            *log = (bin.norm() + FORMANT_LOG_FLOOR).ln();
        }
        self.frame_lifter = self.lifter;
        for pass in 0..FORMANT_ENVELOPE_PASSES {
            self.smooth(forward, inverse, pass == 0 && self.adaptive);
            for (log, envelope) in self.log.iter_mut().zip(&self.envelope) {
                *log = log.max(*envelope);
            }
        }
    }

    /// Fills `envelope` with `log` cepstrally smoothed. With `detect`, first
    /// sets the frame's lifter from its cepstral pitch peak.
    fn smooth(
        &mut self,
        forward: &dyn RealToComplex<f32>,
        inverse: &dyn ComplexToReal<f32>,
        detect: bool,
    ) {
        let size = self.size;
        for (spare, log) in self.spare.iter_mut().zip(&self.log) {
            *spare = Complex::new(*log, 0.0);
        }
        let _ = inverse.process_with_scratch(
            &mut self.spare,
            &mut self.time,
            &mut self.inverse_scratch,
        );
        // Keep the low quefrencies (and their mirror), scaled back by 1/N.
        let scale = 1.0 / size as f32;
        if detect {
            self.frame_lifter = self.pitch_lifter(scale);
        }
        let lifter = self.frame_lifter;
        for (index, value) in self.time.iter_mut().enumerate() {
            let keep = index < lifter || index > size - lifter;
            *value = if keep { *value * scale } else { 0.0 };
        }
        let _ = forward.process_with_scratch(
            &mut self.time,
            &mut self.spare,
            &mut self.forward_scratch,
        );
        for (envelope, bin) in self.envelope.iter_mut().zip(&self.spare) {
            *envelope = bin.re;
        }
    }

    /// The lifter for the cepstrum in `time` (unscaled by `scale`): a share
    /// of its pitch period if it has a clear one, else the fixed lifter.
    fn pitch_lifter(&self, scale: f32) -> usize {
        let (shortest, longest) = self.periods;
        let Some((period, peak)) = self
            .time
            .get(shortest..=longest)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(offset, value)| (shortest + offset, value * scale))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return self.lifter;
        };
        if peak < FORMANT_VOICED_CEPSTRUM {
            return self.lifter;
        }
        ((period as f32 * FORMANT_ADAPTIVE_FRACTION) as usize).clamp(self.lifter, self.max_lifter)
    }

    fn energy(&self) -> f32 {
        self.bins.iter().map(Complex::norm_sqr).sum()
    }

    /// Scales each bin by the envelope at `warp` times its frequency (bent
    /// by `tilt` below the pivot) over the envelope at its own.
    fn apply_warp(&mut self, warp: f32, tilt: f32) {
        let last = self.envelope.len() - 1;
        let pivot = self.pivot;
        for (index, bin) in self.bins.iter_mut().enumerate() {
            let bend = if tilt == 0.0 {
                1.0
            } else {
                (index.max(1) as f32 / pivot).min(1.0).powf(tilt)
            };
            let source = (index as f32 * warp * bend).min(last as f32);
            let whole = source as usize;
            let frac = source - whole as f32;
            let near = self.envelope[whole];
            let far = self.envelope[(whole + 1).min(last)];
            let target = near + (far - near) * frac;
            let log_gain =
                (target - self.envelope[index]).clamp(-FORMANT_MAX_LOG_GAIN, FORMANT_MAX_LOG_GAIN);
            *bin *= log_gain.exp();
        }
    }
}
