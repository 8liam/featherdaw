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
//! Everything is allocated in `allocate`; `tick` only reads and writes
//! buffers.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::{
    FORMANT_ENVELOPE_PASSES, FORMANT_FRAME_SECONDS, FORMANT_LIFTER_SECONDS, FORMANT_LOG_FLOOR,
    FORMANT_MAX_LOG_GAIN, FORMANT_OVERLAP, FORMANT_UNITY, PI,
};
use crate::config::CHANNELS;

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
    lifter: usize,
    /// Next queue position; frames run when it reaches `size`.
    rover: usize,
    forward: Option<Arc<dyn RealToComplex<f32>>>,
    inverse: Option<Arc<dyn ComplexToReal<f32>>>,
    forward_scratch: Vec<Complex<f32>>,
    inverse_scratch: Vec<Complex<f32>>,
    window: Vec<f32>,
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
        let size = ((sample_rate * frame_seconds).round() as usize)
            .next_power_of_two()
            .max(FORMANT_OVERLAP * 2);
        self.size = size;
        self.hop = size / FORMANT_OVERLAP;
        self.lifter = ((sample_rate * FORMANT_LIFTER_SECONDS).round() as usize).clamp(1, size / 4);
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        self.forward_scratch = forward.make_scratch_vec();
        self.inverse_scratch = inverse.make_scratch_vec();
        self.bins = forward.make_output_vec();
        self.spare = forward.make_output_vec();
        self.forward = Some(forward);
        self.inverse = Some(inverse);
        self.window = (0..size)
            .map(|index| (0.5 - 0.5 * (2.0 * PI * index as f64 / size as f64).cos()) as f32)
            .collect();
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
            for index in 0..CHANNELS {
                self.frame(index, warp);
            }
        }
        out
    }

    /// Transforms the queued input of one channel, warps it and adds it to
    /// the output.
    fn frame(&mut self, index: usize, warp: f64) {
        let (Some(forward), Some(inverse)) = (self.forward.clone(), self.inverse.clone()) else {
            return;
        };
        let (size, hop) = (self.size, self.hop);
        for ((time, sample), weight) in self
            .time
            .iter_mut()
            .zip(&self.channels[index].input)
            .zip(&self.window)
        {
            *time = sample * weight;
        }
        // The lengths come from the same plan, so the transforms cannot fail.
        let _ =
            forward.process_with_scratch(&mut self.time, &mut self.bins, &mut self.forward_scratch);
        if (warp - 1.0).abs() > FORMANT_UNITY {
            self.estimate_envelope(forward.as_ref(), inverse.as_ref());
            self.apply_warp(warp as f32);
        }
        let last = self.bins.len() - 1;
        self.bins[0].im = 0.0;
        self.bins[last].im = 0.0;
        let _ =
            inverse.process_with_scratch(&mut self.bins, &mut self.time, &mut self.inverse_scratch);
        // Hann analysis and synthesis at a quarter hop sum to 3/2.
        let gain = 2.0 / (3.0 * size as f32);
        let channel = &mut self.channels[index];
        for ((sum, time), weight) in channel.sum.iter_mut().zip(&self.time).zip(&self.window) {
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
        for _ in 0..FORMANT_ENVELOPE_PASSES {
            self.smooth(forward, inverse);
            for (log, envelope) in self.log.iter_mut().zip(&self.envelope) {
                *log = log.max(*envelope);
            }
        }
    }

    /// Fills `envelope` with `log` cepstrally smoothed.
    fn smooth(&mut self, forward: &dyn RealToComplex<f32>, inverse: &dyn ComplexToReal<f32>) {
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
        for (index, value) in self.time.iter_mut().enumerate() {
            let keep = index < self.lifter || index > size - self.lifter;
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

    /// Scales each bin by the envelope at `warp` times its frequency over
    /// the envelope at its own.
    fn apply_warp(&mut self, warp: f32) {
        let last = self.envelope.len() - 1;
        for (index, bin) in self.bins.iter_mut().enumerate() {
            let source = (index as f32 * warp).min(last as f32);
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
