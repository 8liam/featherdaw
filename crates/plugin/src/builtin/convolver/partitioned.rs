//! Uniformly partitioned overlap-save convolution in the frequency domain.
//!
//! Input collects in blocks of `PARTITION` frames. Each full block is
//! transformed once, kept in a frequency-domain delay line, and multiplied
//! against every partition of the kernel. Output lags input by one block.
//! Everything is allocated in `new`; `tick` only reads and writes buffers.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::config::PARTITION;

/// Transform size: two partitions.
const SIZE: usize = PARTITION * 2;
/// Bins of the real transform.
const BINS: usize = PARTITION + 1;

/// Forward and inverse plans with their scratch, shared by the channels.
pub(super) struct Fft {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    forward_scratch: Vec<Complex<f32>>,
    inverse_scratch: Vec<Complex<f32>>,
}

impl Fft {
    pub(super) fn new() -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(SIZE);
        let inverse = planner.plan_fft_inverse(SIZE);
        Self {
            forward_scratch: forward.make_scratch_vec(),
            inverse_scratch: inverse.make_scratch_vec(),
            forward,
            inverse,
        }
    }

    /// Transforms `time` into `bins`. `time` is used as scratch.
    fn forward(&mut self, time: &mut [f32], bins: &mut [Complex<f32>]) {
        // The lengths come from the same plan, so the transform cannot fail.
        let _ = self
            .forward
            .process_with_scratch(time, bins, &mut self.forward_scratch);
    }

    /// Transforms `bins` back into `time`. `bins` is used as scratch.
    fn inverse(&mut self, bins: &mut [Complex<f32>], time: &mut [f32]) {
        bins[0].im = 0.0;
        bins[BINS - 1].im = 0.0;
        let _ = self
            .inverse
            .process_with_scratch(bins, time, &mut self.inverse_scratch);
    }
}

/// One channel of an impulse, cut into transformed partitions.
#[derive(Default)]
pub(super) struct Kernel {
    partitions: usize,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Kernel {
    pub(super) fn new(impulse: &[f32], fft: &mut Fft) -> Self {
        let partitions = impulse.len().div_ceil(PARTITION);
        let mut re = Vec::with_capacity(partitions * BINS);
        let mut im = Vec::with_capacity(partitions * BINS);
        let mut time = vec![0.0; SIZE];
        let mut bins = vec![Complex::default(); BINS];
        for chunk in impulse.chunks(PARTITION) {
            time.fill(0.0);
            time[..chunk.len()].copy_from_slice(chunk);
            fft.forward(&mut time, &mut bins);
            re.extend(bins.iter().map(|bin| bin.re));
            im.extend(bins.iter().map(|bin| bin.im));
        }
        Self { partitions, re, im }
    }

    pub(super) fn partitions(&self) -> usize {
        self.partitions
    }
}

/// The running state of one channel.
pub(super) struct Convolution {
    /// Frames of the block being collected.
    input: Vec<f32>,
    /// The previous and the current block.
    window: Vec<f32>,
    /// Transform input and output in the time domain.
    time: Vec<f32>,
    bins: Vec<Complex<f32>>,
    /// Transformed past blocks, `slots` of `BINS` each, newest at `head`.
    history_re: Vec<f32>,
    history_im: Vec<f32>,
    slots: usize,
    head: usize,
    sum_re: Vec<f32>,
    sum_im: Vec<f32>,
    /// The block being played out.
    output: Vec<f32>,
    position: usize,
}

impl Convolution {
    /// Room for kernels of up to `partitions` partitions.
    pub(super) fn new(partitions: usize) -> Self {
        let slots = partitions.max(1);
        Self {
            input: vec![0.0; PARTITION],
            window: vec![0.0; SIZE],
            time: vec![0.0; SIZE],
            bins: vec![Complex::default(); BINS],
            history_re: vec![0.0; slots * BINS],
            history_im: vec![0.0; slots * BINS],
            slots,
            head: 0,
            sum_re: vec![0.0; BINS],
            sum_im: vec![0.0; BINS],
            output: vec![0.0; PARTITION],
            position: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.input.fill(0.0);
        self.window.fill(0.0);
        self.history_re.fill(0.0);
        self.history_im.fill(0.0);
        self.output.fill(0.0);
        self.head = 0;
        self.position = 0;
    }

    /// Takes one input frame and returns the output frame `PARTITION` later.
    #[inline]
    pub(super) fn tick(&mut self, sample: f32, kernel: &Kernel, fft: &mut Fft) -> f32 {
        let out = self.output[self.position];
        self.input[self.position] = sample;
        self.position += 1;
        if self.position == PARTITION {
            self.position = 0;
            self.block(kernel, fft);
        }
        out
    }

    fn block(&mut self, kernel: &Kernel, fft: &mut Fft) {
        self.window.copy_within(PARTITION.., 0);
        self.window[PARTITION..].copy_from_slice(&self.input);
        self.time.copy_from_slice(&self.window);
        fft.forward(&mut self.time, &mut self.bins);
        self.head = (self.head + 1) % self.slots;
        let at = self.head * BINS;
        for (index, bin) in self.bins.iter().enumerate() {
            self.history_re[at + index] = bin.re;
            self.history_im[at + index] = bin.im;
        }
        self.sum_re.fill(0.0);
        self.sum_im.fill(0.0);
        for partition in 0..kernel.partitions.min(self.slots) {
            let slot = (self.head + self.slots - partition) % self.slots;
            let past = slot * BINS..slot * BINS + BINS;
            let taps = partition * BINS..partition * BINS + BINS;
            multiply_add(
                (&mut self.sum_re, &mut self.sum_im),
                (&self.history_re[past.clone()], &self.history_im[past]),
                (&kernel.re[taps.clone()], &kernel.im[taps]),
            );
        }
        for (bin, (re, im)) in self
            .bins
            .iter_mut()
            .zip(self.sum_re.iter().zip(&self.sum_im))
        {
            *bin = Complex::new(*re, *im);
        }
        fft.inverse(&mut self.bins, &mut self.time);
        let scale = 1.0 / SIZE as f32;
        for (out, sample) in self.output.iter_mut().zip(&self.time[PARTITION..]) {
            *out = sample * scale;
        }
    }
}

/// `sum += a * b` over complex bins held as separate real and imaginary parts.
#[inline]
fn multiply_add(sum: (&mut [f32], &mut [f32]), a: (&[f32], &[f32]), b: (&[f32], &[f32])) {
    let (sum_re, sum_im) = sum;
    let (a_re, a_im) = a;
    let (b_re, b_im) = b;
    for index in 0..sum_re.len().min(sum_im.len()) {
        let (ar, ai, br, bi) = (a_re[index], a_im[index], b_re[index], b_im[index]);
        sum_re[index] += ar * br - ai * bi;
        sum_im[index] += ar * bi + ai * br;
    }
}
