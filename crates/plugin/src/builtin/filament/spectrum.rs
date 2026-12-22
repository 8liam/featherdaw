//! Additive synthesis by inverse FFT. A frame of partials is written into a
//! spectrum, each as the main lobe of a Blackman-Harris window, transformed
//! once, and reshaped into a triangle that overlap-adds with its neighbours.
//! A partial costs eight bins per frame instead of a sine every sample, and
//! noise comes almost free: whole pre-transformed frames of it are scaled
//! into the same spectrum. The oscillator bank it was measured against is in
//! `bank.rs`.

use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner};

use super::config::*;
use super::map::{GRID, grid_position};
use super::maths::{cosine, sine};
use crate::builtin::instrument::Noise;
use crate::config::CHANNELS;

/// Bins a window's main lobe covers.
const TAPS: usize = 8;
/// Fractions of a bin the lobe is tabulated at.
const LOBE_STEPS: usize = 1_024;
/// Bins kept either side of the spectrum, for lobes that run past its ends.
const PAD: usize = 8;
/// The four-term Blackman-Harris window.
pub(super) const WINDOW: [f64; 4] = [0.358_75, 0.488_29, 0.141_28, 0.011_68];

/// The window at `x`, -1/2 to 1/2 across it.
pub(super) fn window(x: f64) -> f64 {
    WINDOW
        .iter()
        .enumerate()
        .map(|(term, weight)| weight * (TAU * term as f64 * x).cos())
        .sum()
}

/// The window's transform `x` bins from its centre, `WINDOW[0]` at 0.
pub(super) fn lobe(x: f64) -> f64 {
    let sinc = |x: f64| {
        if x.abs() < 1e-9 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        }
    };
    WINDOW
        .iter()
        .enumerate()
        .map(|(term, weight)| weight * 0.5 * (sinc(x - term as f64) + sinc(x + term as f64)))
        .sum()
}

/// Transformed frames of one stretch of white noise, a hop apart. Played in
/// order they overlap-add back to exactly that stretch, so the noise has no
/// flutter at the frame rate.
struct NoiseFrames {
    bins: usize,
    /// `count` frames of `bins` real parts, then as many imaginary ones.
    re: Vec<f32>,
    im: Vec<f32>,
}

/// Everything that depends only on the transform size, shared by every
/// instance.
pub(super) struct Tables {
    size: usize,
    inverse: Arc<dyn ComplexToReal<f32>>,
    lobes: Vec<[f32; TAPS]>,
    /// Turns the window into a triangle, from the frame's centre outwards.
    reshape: Vec<f32>,
    noise: NoiseFrames,
    /// Frames of noise before it repeats.
    noise_count: usize,
}

static CACHE: Mutex<Vec<Arc<Tables>>> = Mutex::new(Vec::new());

/// The transform size for a sample rate: about 21 ms.
pub(super) fn size_for(rate: f64) -> usize {
    ((rate * FRAME_SECONDS).round() as usize)
        .next_power_of_two()
        .clamp(MIN_FRAME, MAX_FRAME)
}

impl Tables {
    /// The tables of `size`, built once per process. Not for the audio
    /// thread.
    pub(super) fn shared(size: usize) -> Arc<Self> {
        let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tables) = cache.iter().find(|tables| tables.size == size) {
            return Arc::clone(tables);
        }
        let tables = Arc::new(Self::new(size));
        cache.push(Arc::clone(&tables));
        tables
    }

    fn new(size: usize) -> Self {
        let hop = size / OVERLAP;
        let mut planner = RealFftPlanner::<f32>::new();
        let lobes = (0..LOBE_STEPS)
            .map(|step| {
                let fraction = step as f64 / LOBE_STEPS as f64;
                std::array::from_fn(|tap| {
                    let offset = tap as f64 - (TAPS / 2 - 1) as f64 - fraction;
                    lobe(offset) as f32
                })
            })
            .collect();
        let reshape = (0..=hop)
            .map(|n| {
                let triangle = 1.0 - n as f64 / hop as f64;
                (triangle / window(n as f64 / size as f64)) as f32
            })
            .collect();
        let forward = planner.plan_fft_forward(size);
        let bins = size / 2 + 1;
        let noise_count = NOISE_FRAMES / hop;
        let mut source = Noise::seeded(NOISE_SEED);
        // White noise of unit RMS: a uniform -1 to 1 has a third of that power.
        let samples: Vec<f32> = (0..noise_count * hop)
            .map(|_| (source.next() * 3.0_f64.sqrt()) as f32)
            .collect();
        let (mut re, mut im) = (Vec::new(), Vec::new());
        let mut input = forward.make_input_vec();
        let mut output = forward.make_output_vec();
        for frame in 0..noise_count {
            for (n, value) in input.iter_mut().enumerate() {
                // The frame's centre sits at sample 0 of the transform.
                let offset = (n + size / 2) % size;
                let at = (frame * hop + offset + samples.len() - size / 2) % samples.len();
                let x = offset as f64 / size as f64 - 0.5;
                *value = samples[at] * window(x) as f32;
            }
            // The buffers come from the plan, so the lengths always match.
            let _ = forward.process(&mut input, &mut output);
            let scale = 1.0 / size as f32;
            re.extend(output.iter().map(|bin| bin.re * scale));
            im.extend(output.iter().map(|bin| bin.im * scale));
        }
        Self {
            size,
            inverse: planner.plan_fft_inverse(size),
            lobes,
            reshape,
            noise: NoiseFrames { bins, re, im },
            noise_count,
        }
    }
}

/// Dense lists of the partials sounding in one frame.
pub(super) struct Partials<'a> {
    /// Frequency in cycles per sample.
    pub step: &'a [f32],
    pub amp: &'a [f32],
    /// Phase at the frame's centre, in cycles.
    pub phase: &'a [f32],
}

/// One channel's spectrum with room for lobes past either end.
#[derive(Default)]
struct Channel {
    re: Vec<f32>,
    im: Vec<f32>,
}

/// The spectrum being filled, and the transform out of it.
pub(super) struct Synth {
    tables: Arc<Tables>,
    channels: [Channel; CHANNELS],
    packed: Vec<Complex<f32>>,
    time: Vec<f32>,
    scratch: Vec<Complex<f32>>,
    /// Each bin's place on the band grid.
    places: Vec<f32>,
}

impl Synth {
    /// A synth for `rate`. Allocates.
    pub(super) fn new(rate: f64) -> Self {
        let size = size_for(rate);
        let tables = Tables::shared(size);
        let bins = size / 2 + 1;
        let channel = || Channel {
            re: vec![0.0; bins + 2 * PAD],
            im: vec![0.0; bins + 2 * PAD],
        };
        Self {
            channels: [channel(), channel()],
            packed: tables.inverse.make_input_vec(),
            time: tables.inverse.make_output_vec(),
            scratch: tables.inverse.make_scratch_vec(),
            places: (0..bins)
                .map(|bin| grid_position((bin as f64 * rate / size as f64).max(1.0).log2() as f32))
                .collect(),
            tables,
        }
    }

    /// Frames between spectra.
    pub(super) fn hop(&self) -> usize {
        self.tables.size / OVERLAP
    }

    /// Frames of noise before it repeats.
    pub(super) fn noise_count(&self) -> usize {
        self.tables.noise_count
    }

    pub(super) fn clear(&mut self) {
        for channel in &mut self.channels {
            channel.re.fill(0.0);
            channel.im.fill(0.0);
        }
    }

    /// Adds partials at `gains`. Steps must lie from 0 to 1/2.
    pub(super) fn add(&mut self, partials: &Partials<'_>, gains: [f32; CHANNELS]) {
        let size = self.tables.size as f32;
        let [left, right] = &mut self.channels;
        for ((&step, &amp), &phase) in partials.step.iter().zip(partials.amp).zip(partials.phase) {
            let bin = step * size;
            let whole = bin as usize;
            let row = ((bin - whole as f32) * LOBE_STEPS as f32) as usize;
            let taps = &self.tables.lobes[row.min(LOBE_STEPS - 1)];
            // Half the amplitude: the mirrored half is implied.
            let (re, im) = (0.5 * amp * cosine(phase), 0.5 * amp * sine(phase));
            let first = whole + PAD + 1 - TAPS / 2;
            for (channel, gain) in [&mut *left, &mut *right].into_iter().zip(gains) {
                let (re, im) = (re * gain, im * gain);
                let Some(real) = channel.re[first..].first_chunk_mut::<TAPS>() else {
                    continue;
                };
                for (bin, tap) in real.iter_mut().zip(taps) {
                    *bin += tap * re;
                }
                let Some(imaginary) = channel.im[first..].first_chunk_mut::<TAPS>() else {
                    continue;
                };
                for (bin, tap) in imaginary.iter_mut().zip(taps) {
                    *bin += tap * im;
                }
            }
        }
    }

    /// Adds noise frame `frame` to one channel, shaped by `bands`: the RMS
    /// level at each point of the band grid.
    pub(super) fn add_noise(&mut self, channel: usize, frame: usize, bands: &[f32; GRID]) {
        let noise = &self.tables.noise;
        let from = (frame % self.tables.noise_count) * noise.bins;
        let range = from..from + noise.bins;
        let target = &mut self.channels[channel];
        let bins = target.re[PAD..].iter_mut().zip(&mut target.im[PAD..]);
        let source = noise.re[range.clone()].iter().zip(&noise.im[range]);
        for (((re, im), (noise_re, noise_im)), &place) in bins.zip(source).zip(&self.places) {
            let band = (place as usize).min(GRID - 2);
            let mix = place - band as f32;
            let gain = bands[band] + (bands[band + 1] - bands[band]) * mix;
            *re += gain * noise_re;
            *im += gain * noise_im;
        }
    }

    /// Transforms one channel: adds the frame's first half to `overlap`,
    /// giving a finished hop in `ready`, and leaves its second half in
    /// `overlap`.
    pub(super) fn finish(&mut self, channel: usize, ready: &mut [f32], overlap: &mut [f32]) {
        let size = self.tables.size;
        let half = size / 2;
        let Channel { re, im } = &self.channels[channel];
        for (bin, packed) in self.packed.iter_mut().enumerate() {
            *packed = Complex::new(re[bin + PAD], im[bin + PAD]);
        }
        // What fell past either end comes back mirrored.
        for bin in 0..PAD {
            let (low, high) = (PAD - bin, half + PAD + bin);
            self.packed[bin].re += re[low];
            self.packed[bin].im -= im[low];
            self.packed[half - bin].re += re[high];
            self.packed[half - bin].im -= im[high];
        }
        self.packed[0].im = 0.0;
        self.packed[half].im = 0.0;
        // The buffers come from the plan, so the lengths always match.
        let _ = self.tables.inverse.process_with_scratch(
            &mut self.packed,
            &mut self.time,
            &mut self.scratch,
        );
        let hop = overlap.len().min(ready.len());
        let reshape = &self.tables.reshape;
        for (n, ready) in ready.iter_mut().enumerate().take(hop) {
            *ready = overlap[n] + self.time[size - hop + n] * reshape[hop - n];
        }
        for (n, overlap) in overlap.iter_mut().enumerate().take(hop) {
            *overlap = self.time[n] * reshape[n];
        }
    }
}
