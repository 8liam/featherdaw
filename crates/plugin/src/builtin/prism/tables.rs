//! Band-limited wavetables. Every frame is stored as a chain of copies with
//! fewer harmonics, built once on the UI thread; the audio thread only reads.
//! The built-in tables are generated from formulas, never from recordings.

use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use super::config::*;
use crate::builtin::wavetable_file::IMPORTED;

/// Length of each band-limited copy.
const MIP_LENS: [usize; MIP_LEVELS] = mip_lens();
/// Start of each copy inside a frame's chain.
const MIP_OFFSETS: [usize; MIP_LEVELS] = mip_offsets();
/// Samples in one frame's chain of copies.
const FRAME_STRIDE: usize = MIP_OFFSETS[MIP_LEVELS - 1] + MIP_LENS[MIP_LEVELS - 1];

const fn mip_lens() -> [usize; MIP_LEVELS] {
    let mut lens = [0; MIP_LEVELS];
    let mut level = 0;
    while level < MIP_LEVELS {
        // Four samples per period of the top harmonic, within the frame size.
        let len = (FRAME_SIZE * 2) >> level;
        lens[level] = if len > FRAME_SIZE {
            FRAME_SIZE
        } else if len < MIN_MIP_LEN {
            MIN_MIP_LEN
        } else {
            len
        };
        level += 1;
    }
    lens
}

const fn mip_offsets() -> [usize; MIP_LEVELS] {
    let lens = mip_lens();
    let mut offsets = [0; MIP_LEVELS];
    let mut level = 1;
    while level < MIP_LEVELS {
        offsets[level] = offsets[level - 1] + lens[level - 1];
        level += 1;
    }
    offsets
}

/// Highest harmonic kept at `level`.
fn harmonics(level: usize) -> usize {
    ((FRAME_SIZE / 2) >> level).min(MIP_LENS[level] / 2 - 1)
}

/// The copy that keeps every harmonic below Nyquist for a phase step in
/// cycles per frame.
pub(super) fn mip_level(step: f64) -> usize {
    let ratio = step.abs() * FRAME_SIZE as f64;
    if ratio <= 1.0 {
        0
    } else {
        (ratio.log2().ceil() as usize).min(MIP_LEVELS - 1)
    }
}

/// Fourier coefficients of one frame: harmonic `k` sounds as
/// `re * cos(k t) - im * sin(k t)`.
type Spectrum = Vec<(f64, f64)>;

/// Frames of band-limited copies, read with linear interpolation.
pub(super) struct Wavetable {
    frames: usize,
    data: Vec<f32>,
}

impl Wavetable {
    /// Builds a table from one spectrum per frame.
    fn from_spectra(spectra: &[Spectrum]) -> Self {
        let frames = spectra.len().max(1);
        let mut data = vec![0.0; frames * FRAME_STRIDE];
        let mut re = vec![0.0; FRAME_SIZE];
        let mut im = vec![0.0; FRAME_SIZE];
        for (frame, spectrum) in spectra.iter().enumerate() {
            let chain = &mut data[frame * FRAME_STRIDE..(frame + 1) * FRAME_STRIDE];
            for level in 0..MIP_LEVELS {
                let len = MIP_LENS[level];
                let (re, im) = (&mut re[..len], &mut im[..len]);
                re.fill(0.0);
                im.fill(0.0);
                for (k, &(c_re, c_im)) in spectrum.iter().enumerate().take(harmonics(level) + 1) {
                    if k == 0 {
                        continue;
                    }
                    re[k] = c_re * 0.5;
                    im[k] = c_im * 0.5;
                    re[len - k] = c_re * 0.5;
                    im[len - k] = -c_im * 0.5;
                }
                fft(re, im, true);
                let copy = &mut chain[MIP_OFFSETS[level]..MIP_OFFSETS[level] + len];
                for (out, value) in copy.iter_mut().zip(re.iter()) {
                    *out = *value as f32;
                }
            }
            // Normalize by the peak of the full-band copy.
            let peak = chain[..MIP_LENS[0]]
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            if peak > f32::EPSILON {
                chain.iter_mut().for_each(|sample| *sample /= peak);
            }
        }
        Self { frames, data }
    }

    /// Builds a table from single cycles of `FRAME_SIZE` samples each.
    pub(super) fn from_cycles(cycles: &[Vec<f64>]) -> Self {
        let spectra: Vec<Spectrum> = cycles.iter().map(|cycle| analyze(cycle)).collect();
        Self::from_spectra(&spectra)
    }

    /// The sample at `phase` (0.0 to 1.0) of copy `level`, crossfading from
    /// frame `first` to the next frame by `mix`.
    #[inline]
    pub(super) fn read(&self, first: usize, mix: f32, level: usize, phase: f64) -> f32 {
        let len = MIP_LENS[level];
        let mask = len - 1;
        let position = phase * len as f64;
        let index = position as usize & mask;
        let fraction = (position - position.floor()) as f32;
        let next = (index + 1) & mask;
        let base = first * FRAME_STRIDE + MIP_OFFSETS[level];
        let a =
            self.data[base + index] + (self.data[base + next] - self.data[base + index]) * fraction;
        if mix <= 0.0 || first + 1 >= self.frames {
            return a;
        }
        let base = base + FRAME_STRIDE;
        let b =
            self.data[base + index] + (self.data[base + next] - self.data[base + index]) * fraction;
        a + (b - a) * mix
    }
}

/// The frame index and crossfade for a scan position from 0.0 to 1.0.
pub(super) fn frame_position(table: &Wavetable, position: f64) -> (usize, f32) {
    let scaled = position.clamp(0.0, 1.0) * (table.frames - 1) as f64;
    let first = (scaled as usize).min(table.frames - 1);
    (first, (scaled - first as f64) as f32)
}

/// The Fourier coefficients of one cycle of `FRAME_SIZE` samples. DC is dropped.
fn analyze(cycle: &[f64]) -> Spectrum {
    let mut re = vec![0.0; FRAME_SIZE];
    let mut im = vec![0.0; FRAME_SIZE];
    for (out, sample) in re.iter_mut().zip(cycle) {
        *out = *sample;
    }
    fft(&mut re, &mut im, false);
    let scale = 2.0 / FRAME_SIZE as f64;
    (0..=MAX_HARMONIC)
        .map(|k| {
            if k == 0 {
                (0.0, 0.0)
            } else {
                (re[k] * scale, im[k] * scale)
            }
        })
        .collect()
}

/// In-place radix-2 FFT. `inverse` uses the positive exponent and does not scale.
fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let angle = sign * TAU / len as f64;
        let (w_im, w_re) = angle.sin_cos();
        for start in (0..n).step_by(len) {
            let (mut c_re, mut c_im) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let t_re = re[b] * c_re - im[b] * c_im;
                let t_im = re[b] * c_im + im[b] * c_re;
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
                let next = c_re * w_re - c_im * w_im;
                c_im = c_re * w_im + c_im * w_re;
                c_re = next;
            }
        }
        len <<= 1;
    }
}

/// A sine-phase spectrum from harmonic amplitudes.
fn sines(amplitude: impl Fn(usize) -> f64) -> Spectrum {
    (0..=MAX_HARMONIC)
        .map(|k| {
            if k == 0 {
                (0.0, 0.0)
            } else {
                (0.0, -amplitude(k))
            }
        })
        .collect()
}

/// One cycle sampled from a function of phase.
fn cycle(shape: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..FRAME_SIZE)
        .map(|n| shape(n as f64 / FRAME_SIZE as f64))
        .collect()
}

/// A built-in table: a formula of scan position (0.0 to 1.0).
enum Recipe {
    Time(fn(f64, f64) -> f64),
    Spectral(fn(f64, usize) -> f64),
}

fn saw(phase: f64) -> f64 {
    1.0 - 2.0 * phase
}

fn classic(position: f64, phase: f64) -> f64 {
    let shapes = [
        (phase * TAU).sin(),
        1.0 - 4.0 * (phase - 0.5).abs(),
        saw((phase + 0.5).fract()),
        if phase < 0.5 { 1.0 } else { -1.0 },
    ];
    let scaled = position * (shapes.len() - 1) as f64;
    let first = (scaled as usize).min(shapes.len() - 2);
    let mix = scaled - first as f64;
    shapes[first] * (1.0 - mix) + shapes[first + 1] * mix
}

fn ladder(position: f64, k: usize) -> f64 {
    let corner = 1.0 + position * 200.0;
    let k = k as f64;
    1.0 / k / (1.0 + (k / corner).powi(4))
}

fn pulse(position: f64, phase: f64) -> f64 {
    let width = 0.5 - position * 0.47;
    if phase < width { 1.0 } else { -1.0 }
}

fn vowel(position: f64, k: usize) -> f64 {
    let scaled = position * (VOWELS.len() - 1) as f64;
    let first = (scaled as usize).min(VOWELS.len() - 2);
    let mix = scaled - first as f64;
    let frequency = k as f64 * FORMANT_FUNDAMENTAL;
    let mut amplitude = 0.0;
    for (formant, gain) in FORMANT_GAINS.iter().enumerate() {
        let center = VOWELS[first][formant] * (1.0 - mix) + VOWELS[first + 1][formant] * mix;
        let distance = (frequency - center) / FORMANT_WIDTH_HZ;
        amplitude += gain * (-0.5 * distance * distance).exp();
    }
    amplitude / (k as f64).sqrt()
}

fn odd_even(position: f64, k: usize) -> f64 {
    let weight = if k % 2 == 1 {
        1.0 - 0.8 * position
    } else {
        position
    };
    weight / k as f64
}

fn partial(position: f64, k: usize) -> f64 {
    let place = 1.0 + position * 31.0;
    let distance = (k as f64 - place).abs();
    (1.0 - distance).max(0.0)
}

fn sync(position: f64, phase: f64) -> f64 {
    let ratio = 1.0 + position * (SYNC_MAX_RATIO - 1.0);
    saw((phase * ratio).fract()) * (1.0 - phase).sqrt()
}

fn fold(position: f64, phase: f64) -> f64 {
    let drive = 1.0 + position * 7.0;
    (drive * (phase * TAU).sin() * PI * 0.5).sin()
}

fn primes(position: f64, k: usize) -> f64 {
    const PRIMES: [usize; 12] = [1, 2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31];
    PRIMES
        .iter()
        .position(|&prime| prime == k)
        .map_or(0.0, |index| {
            let tilt = index as f64 / (PRIMES.len() - 1) as f64;
            let toward = 1.0 - (tilt - position).abs();
            toward.max(0.05) / (1.0 + index as f64 * 0.3)
        })
}

fn steps(position: f64, phase: f64) -> f64 {
    let levels = 32.0 - position * 30.0;
    ((phase * TAU).sin() * levels).round() / levels
}

/// The built-in recipes, in `TABLE_LABELS` order.
const RECIPES: [Recipe; USER_TABLE] = [
    Recipe::Time(classic),
    Recipe::Spectral(ladder),
    Recipe::Time(pulse),
    Recipe::Spectral(vowel),
    Recipe::Spectral(odd_even),
    Recipe::Spectral(partial),
    Recipe::Time(sync),
    Recipe::Time(fold),
    Recipe::Spectral(primes),
    Recipe::Time(steps),
];

fn build(recipe: &Recipe) -> Wavetable {
    let spectra: Vec<Spectrum> = (0..BUILTIN_FRAMES)
        .map(|frame| {
            let position = frame as f64 / (BUILTIN_FRAMES - 1) as f64;
            match recipe {
                Recipe::Time(shape) => analyze(&cycle(|phase| shape(position, phase))),
                Recipe::Spectral(amplitude) => sines(|k| amplitude(position, k)),
            }
        })
        .collect();
    Wavetable::from_spectra(&spectra)
}

/// The built-in tables, generated on first use and shared by every instance.
pub(super) fn builtin() -> Arc<Vec<Wavetable>> {
    static TABLES: OnceLock<Arc<Vec<Wavetable>>> = OnceLock::new();
    TABLES
        .get_or_init(|| Arc::new(RECIPES.iter().map(build).collect()))
        .clone()
}

/// One cycle of built-in table `table` (a `TABLE_LABELS` index; the
/// imported slot draws the first table) at scan `position` from 0.0 to 1.0,
/// as `out.len()` evenly spaced samples, for drawing.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "for the editor's wavetable preview")
)]
pub fn draw_cycle(table: usize, position: f64, out: &mut [f32]) {
    let tables = builtin();
    let index = if table >= USER_TABLE { 0 } else { table };
    let Some(table) = tables.get(index) else {
        return;
    };
    let (first, mix) = frame_position(table, position);
    let points = out.len().max(1) as f64;
    for (index, sample) in out.iter_mut().enumerate() {
        *sample = table.read(first, mix, 0, index as f64 / points);
    }
}

/// The tables one instance plays.
#[derive(Clone)]
pub(super) struct TableSet {
    builtin: Arc<Vec<Wavetable>>,
    /// The imported table of A and B. C plays A's.
    user: [Option<Arc<Wavetable>>; IMPORTED],
}

impl TableSet {
    pub(super) fn new(user: [Option<Wavetable>; IMPORTED]) -> Self {
        Self {
            builtin: builtin(),
            user: user.map(|table| table.map(Arc::new)),
        }
    }

    /// The table oscillator `oscillator` plays for a parameter value. The
    /// imported slot falls back to the first built-in while no file is loaded.
    pub(super) fn get(&self, oscillator: usize, index: usize) -> &Wavetable {
        let slot = if oscillator < IMPORTED { oscillator } else { 0 };
        let user = self.user.get(slot).and_then(Option::as_ref);
        match (user, index >= USER_TABLE) {
            (Some(user), true) => user,
            (_, true) => &self.builtin[0],
            _ => &self.builtin[index],
        }
    }
}
