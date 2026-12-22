//! The built-in wavetables. Each frame is generated from a formula, either
//! as harmonic amplitudes or as a shape analysed at eight times the frame
//! size, then stored as one band-limited copy per octave. Built once, on the
//! first editor or factory call; the audio thread only reads. Imported files
//! go through the same analysis when an instance is created.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, OnceLock};

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use super::config::*;
use crate::builtin::wavetable_file::{Cycles, IMPORTED};

/// Shapes are sampled this many times finer than a frame before analysis,
/// so their edges fold back far below the kept harmonics.
const ANALYSIS_OVERSAMPLE: usize = 8;
/// Highest harmonic any table keeps: just below the frame's Nyquist bin.
const TOP_HARMONIC: usize = FRAME_SIZE / 2 - 1;

/// Highest harmonic kept at `level`.
const fn harmonics(level: usize) -> usize {
    let count = (FRAME_SIZE / 2) >> level;
    if count > TOP_HARMONIC {
        TOP_HARMONIC
    } else {
        count
    }
}

/// Where each band-limited copy sits in one frame's chain.
struct Layout {
    lens: [usize; MIP_LEVELS],
    offsets: [usize; MIP_LEVELS],
    /// Samples in one frame's chain.
    stride: usize,
}

impl Layout {
    /// `below` samples per period of the top harmonic in the copies under
    /// `DENSE_LEVEL`, and `above` in the rest, none under `shortest`
    /// samples. 0 leaves those copies out.
    const fn new(below: usize, above: usize, shortest: usize) -> Self {
        let mut lens = [0; MIP_LEVELS];
        let mut offsets = [0; MIP_LEVELS];
        let mut stride = 0;
        let mut level = 0;
        while level < MIP_LEVELS {
            let (oversample, shortest) = if level < DENSE_LEVEL {
                (below, MIN_MIP_LEN)
            } else {
                (above, shortest)
            };
            let len = harmonics(level) * oversample;
            lens[level] = if len == 0 {
                0
            } else if len > FRAME_SIZE {
                FRAME_SIZE
            } else if len < shortest {
                shortest
            } else {
                len.next_power_of_two()
            };
            offsets[level] = stride;
            stride += lens[level];
            level += 1;
        }
        Self {
            lens,
            offsets,
            stride,
        }
    }
}

/// The copies unwarped oscillators read.
static PLAIN: Layout = Layout::new(MIP_OVERSAMPLE, MIP_OVERSAMPLE, MIN_MIP_LEN);
/// Denser versions of the high copies, for warped oscillators.
static DENSE: Layout = Layout::new(0, WARP_OVERSAMPLE, MIN_WARP_LEN);
/// The copies of a mirrored frame.
static FOLDED: Layout = Layout::new(MIP_OVERSAMPLE, WARP_OVERSAMPLE, MIN_WARP_LEN);

/// The copy whose top harmonic stays below `MAX_HARMONIC_STEP` for a phase
/// step in cycles per sample.
pub(super) fn mip_level(step: f64) -> usize {
    let top = step.abs() * (FRAME_SIZE / 2) as f64 / MAX_HARMONIC_STEP;
    if top <= 1.0 {
        0
    } else {
        (top.log2().ceil() as usize).min(MIP_LEVELS - 1)
    }
}

/// One set of band-limited copies of every frame.
struct Chains {
    layout: &'static Layout,
    data: Vec<f32>,
}

impl Chains {
    fn new(layout: &'static Layout, frames: usize) -> Self {
        Self {
            layout,
            data: vec![0.0; frames * layout.stride],
        }
    }

    fn frame(&mut self, frame: usize) -> &mut [f32] {
        let stride = self.layout.stride;
        &mut self.data[frame * stride..(frame + 1) * stride]
    }

    /// Copy `level` between frame `first` and the next.
    fn cycle(&self, first: usize, mix: f32, level: usize) -> Cycle<'_> {
        let len = self.layout.lens[level];
        let start = first * self.layout.stride + self.layout.offsets[level];
        let a = &self.data[start..start + len];
        let next = start + self.layout.stride;
        Cycle {
            a,
            // The last frame has none after it and is never mixed.
            b: self.data.get(next..next + len).unwrap_or(a),
            mix,
        }
    }
}

/// Steepest slope of copy `level` in a plain `chain`, over that of a full
/// sine.
fn steepest(chain: &[f32], level: usize) -> f64 {
    let (start, len) = (PLAIN.offsets[level], PLAIN.lens[level]);
    let copy = &chain[start..start + len];
    let rise = copy
        .iter()
        .zip(copy.iter().cycle().skip(1))
        .fold(0.0_f32, |most, (a, b)| most.max((b - a).abs()));
    f64::from(rise) * len as f64 / TAU
}

/// One band-limited cycle: two neighbouring frames and their crossfade.
#[derive(Clone, Copy, Default)]
pub(super) struct Cycle<'a> {
    a: &'a [f32],
    b: &'a [f32],
    mix: f32,
}

impl Cycle<'_> {
    /// The sample at `phase` (0 to 1).
    #[inline(always)]
    pub(super) fn read(&self, phase: f64) -> f64 {
        let len = self.a.len();
        let mask = len - 1;
        let position = phase * len as f64;
        let whole = position.floor();
        let index = whole as usize & mask;
        let fraction = (position - whole) as f32;
        let next = (index + 1) & mask;
        let a = self.a[index] + (self.a[next] - self.a[index]) * fraction;
        if self.mix <= 0.0 {
            return f64::from(a);
        }
        let b = self.b[index] + (self.b[next] - self.b[index]) * fraction;
        f64::from(a + (b - a) * self.mix)
    }
}

/// One table of frames, each a chain of band-limited copies.
pub(super) struct Wavetable {
    frames: usize,
    plain: Chains,
    /// A warp moves the images that linear reading leaves off the harmonics
    /// that would hide them, so warps read the high copies from here.
    dense: Chains,
    /// Each frame read forwards then backwards, for the mirror warp. The
    /// fold's corners need band-limiting of their own.
    folded: Chains,
    /// Steepest slope of every copy of every frame, over that of a full
    /// sine, for the FM warp to judge its sidebands by.
    slopes: Vec<[f64; MIP_LEVELS]>,
}

impl Wavetable {
    /// Builds a table from single cycles of `FRAME_SIZE` samples each.
    fn from_cycles(cycles: Cycles) -> Self {
        let mut builder = Builder::new();
        let mut cycles = cycles.into_iter();
        builder.build(cycles.len().max(1), |builder, _| {
            if let Some(cycle) = cycles.next() {
                builder.analyze(cycle);
            }
        })
    }

    pub(super) fn frames(&self) -> usize {
        self.frames
    }

    /// The frame and crossfade for a position from 0 to 1.
    #[inline]
    pub(super) fn frame_position(&self, position: f64) -> (usize, f32) {
        let scaled = position.clamp(0.0, 1.0) * (self.frames - 1) as f64;
        let first = (scaled as usize).min(self.frames.saturating_sub(2));
        (first, (scaled - first as f64) as f32)
    }

    /// Copy `level` between frame `first` and the next by `mix`.
    pub(super) fn cycle(&self, first: usize, mix: f32, level: usize) -> Cycle<'_> {
        self.plain.cycle(first, mix, level)
    }

    /// `cycle`, for a warp to read.
    pub(super) fn warp_cycle(&self, first: usize, mix: f32, level: usize) -> Cycle<'_> {
        if level < DENSE_LEVEL {
            &self.plain
        } else {
            &self.dense
        }
        .cycle(first, mix, level)
    }

    /// Steepest slope of `cycle`, over that of a full sine. The
    /// crossfade of its two frames' slopes, which it cannot exceed.
    pub(super) fn slope(&self, first: usize, mix: f32, level: usize) -> f64 {
        let a = self.slopes[first][level];
        let b = self.slopes.get(first + 1).map_or(a, |frame| frame[level]);
        a + (b - a) * f64::from(mix)
    }

    /// `cycle`, from the mirrored frames.
    pub(super) fn folded_cycle(&self, first: usize, mix: f32, level: usize) -> Cycle<'_> {
        self.folded.cycle(first, mix, level)
    }
}

/// Every built-in table, in `TABLE_LABELS` order.
pub(super) fn tables() -> &'static [Wavetable; TABLE_COUNT] {
    static TABLES: OnceLock<[Wavetable; TABLE_COUNT]> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut builder = Builder::new();
        std::array::from_fn(|table| builder.table(SOURCES[table]))
    })
}

/// The tables one instance plays.
pub(super) struct TableSet {
    builtin: &'static [Wavetable; TABLE_COUNT],
    imported: [Option<Arc<Wavetable>>; IMPORTED],
}

impl TableSet {
    pub(super) fn new(imported: [Option<Cycles>; IMPORTED]) -> Self {
        Self {
            builtin: tables(),
            imported: imported.map(|cycles| cycles.map(Wavetable::from_cycles).map(Arc::new)),
        }
    }

    /// The imported table of each oscillator.
    pub(super) fn imported(&self) -> &[Option<Arc<Wavetable>>; IMPORTED] {
        &self.imported
    }

    /// Oscillator `osc`'s table: its imported file when it wants one and has
    /// one, else built-in `table`.
    pub(super) fn get(&self, osc: usize, table: usize, imported: bool) -> &Wavetable {
        match &self.imported[osc] {
            Some(file) if imported => file,
            _ => &self.builtin[table],
        }
    }
}

/// Harmonic `k` of a frame: the amplitude of its sine and of its cosine.
type Harmonic = fn(f64, usize) -> (f64, f64);
/// One cycle of a frame at phase 0 to 1.
type Shape = fn(f64, f64) -> f64;

/// How a table's frames are made, from `t` 0 to 1 across the table.
#[derive(Clone, Copy)]
enum Source {
    Spectral(Harmonic),
    Shape(Shape),
}

const SOURCES: [Source; TABLE_COUNT] = [
    Source::Spectral(basic_shapes),
    Source::Spectral(saw_to_square),
    Source::Spectral(pulse_width),
    Source::Spectral(vowels),
    Source::Spectral(harmonic_sweep),
    Source::Shape(digital_steps),
    Source::Shape(hard_sync),
    Source::Shape(wavefold),
    Source::Spectral(drawbars),
    Source::Spectral(comb_sweep),
];

/// FFT plans and scratch, used only while building.
struct Builder {
    planner: RealFftPlanner<f64>,
    bins: Vec<Complex<f64>>,
}

impl Builder {
    fn new() -> Self {
        Self {
            planner: RealFftPlanner::new(),
            bins: vec![Complex::default(); TOP_HARMONIC + 1],
        }
    }

    fn table(&mut self, source: Source) -> Wavetable {
        self.build(TABLE_FRAMES, |builder, frame| {
            builder.spectrum(source, frame as f64 / (TABLE_FRAMES - 1) as f64);
        })
    }

    /// A table of `frames` frames; `fill` puts each one's harmonics in `bins`.
    fn build(&mut self, frames: usize, mut fill: impl FnMut(&mut Self, usize)) -> Wavetable {
        let mut table = Wavetable {
            frames,
            plain: Chains::new(&PLAIN, frames),
            dense: Chains::new(&DENSE, frames),
            folded: Chains::new(&FOLDED, frames),
            slopes: Vec::with_capacity(frames),
        };
        for frame in 0..frames {
            self.bins.fill(Complex::default());
            fill(self, frame);
            let plain = table.plain.frame(frame);
            let dense = table.dense.frame(frame);
            let folded = table.folded.frame(frame);
            self.synthesize(&PLAIN, plain);
            self.synthesize(&DENSE, dense);
            self.fold();
            self.synthesize(&FOLDED, folded);
            let peak = plain[..PLAIN.lens[0]]
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
            if peak > f32::EPSILON {
                for sample in plain.iter_mut().chain(dense).chain(folded) {
                    *sample /= peak;
                }
            }
            table.slopes.push(std::array::from_fn(|level| {
                steepest(table.plain.frame(frame), level)
            }));
        }
        table
    }

    /// Fills `bins` with harmonics 0 to `TOP_HARMONIC` as unit-scaled complex
    /// amplitudes: a cycle is `sum re cos(k t) - im sin(k t)`.
    fn spectrum(&mut self, source: Source, t: f64) {
        match source {
            Source::Spectral(harmonic) => {
                for (k, bin) in self.bins.iter_mut().enumerate().skip(1) {
                    let (sin, cos) = harmonic(t, k);
                    *bin = Complex::new(cos, -sin);
                }
            }
            Source::Shape(shape) => {
                let len = FRAME_SIZE * ANALYSIS_OVERSAMPLE;
                self.analyze(
                    (0..len)
                        .map(|index| shape(t, index as f64 / len as f64))
                        .collect(),
                );
            }
        }
    }

    /// Fills `bins` with the harmonics of one sampled cycle, without its DC.
    fn analyze(&mut self, mut cycle: Vec<f64>) {
        let fft = self.planner.plan_fft_forward(cycle.len());
        let mut output = fft.make_output_vec();
        if fft.process(&mut cycle, &mut output).is_ok() {
            let scale = 2.0 / cycle.len() as f64;
            for (bin, value) in self.bins.iter_mut().zip(&output).skip(1) {
                *bin = value * scale;
            }
        }
    }

    /// Replaces the spectrum in `bins` with that of its cycle read forwards
    /// then backwards at twice the speed.
    fn fold(&mut self) {
        let len = FRAME_SIZE * ANALYSIS_OVERSAMPLE;
        let half = self.cycle(TOP_HARMONIC, len / 2);
        let turned = half.first().into_iter().chain(half.iter().skip(1).rev());
        let folded = half.iter().chain(turned).copied().collect();
        self.analyze(folded);
    }

    /// Writes every band-limited copy `layout` holds of the spectrum.
    fn synthesize(&mut self, layout: &Layout, chain: &mut [f32]) {
        for level in 0..MIP_LEVELS {
            let (start, len) = (layout.offsets[level], layout.lens[level]);
            if len > 0 {
                let cycle = self.cycle(harmonics(level), len);
                for (out, value) in chain[start..start + len].iter_mut().zip(cycle) {
                    *out = value as f32;
                }
            }
        }
    }

    /// One cycle of `len` samples with harmonics up to `top`.
    fn cycle(&mut self, top: usize, len: usize) -> Vec<f64> {
        let fft = self.planner.plan_fft_inverse(len);
        let mut bins = fft.make_input_vec();
        for k in 1..=top.min(len / 2 - 1) {
            bins[k] = self.bins[k] * 0.5;
        }
        let mut output = fft.make_output_vec();
        // A failed transform leaves the cycle silent.
        let _ = fft.process(&mut bins, &mut output);
        output
    }
}

/// Sine to triangle to saw to square.
fn basic_shapes(t: f64, k: usize) -> (f64, f64) {
    let kf = k as f64;
    let odd = k % 2 == 1;
    let sine = f64::from(u8::from(k == 1));
    let triangle = if odd {
        let sign = if (k / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
        sign * 8.0 / (PI * PI * kf * kf)
    } else {
        0.0
    };
    let saw = 2.0 / (PI * kf);
    let square = if odd { 4.0 / (PI * kf) } else { 0.0 };
    let shapes = [sine, triangle, saw, square];
    let scaled = t * 3.0;
    let first = (scaled as usize).min(2);
    let mix = scaled - first as f64;
    (
        shapes[first] + (shapes[first + 1] - shapes[first]) * mix,
        0.0,
    )
}

/// A saw whose even harmonics fade out, leaving a square.
fn saw_to_square(t: f64, k: usize) -> (f64, f64) {
    let saw = 2.0 / (PI * k as f64);
    let gain = if k.is_multiple_of(2) { 1.0 - t } else { 1.0 };
    (saw * gain, 0.0)
}

/// A centred pulse narrowing from a square to a sliver.
fn pulse_width(t: f64, k: usize) -> (f64, f64) {
    let width = 0.5 - 0.47 * t;
    let kf = k as f64;
    (0.0, 4.0 / (PI * kf) * (PI * kf * width).sin())
}

/// Formant centre, gain and width in hertz, for a, e, i, o and u.
const VOWELS: [[(f64, f64, f64); 3]; 5] = [
    [
        (800.0, 1.0, 90.0),
        (1_150.0, 0.5, 100.0),
        (2_900.0, 0.25, 140.0),
    ],
    [
        (400.0, 1.0, 70.0),
        (1_700.0, 0.45, 100.0),
        (2_600.0, 0.3, 130.0),
    ],
    [
        (280.0, 1.0, 60.0),
        (2_250.0, 0.4, 110.0),
        (2_950.0, 0.3, 140.0),
    ],
    [
        (450.0, 1.0, 70.0),
        (800.0, 0.6, 90.0),
        (2_830.0, 0.15, 130.0),
    ],
    [
        (325.0, 1.0, 60.0),
        (700.0, 0.4, 80.0),
        (2_530.0, 0.1, 120.0),
    ],
];
/// The vowel table is voiced as if sung at this pitch.
const VOWEL_PITCH: f64 = 110.0;

/// A sung vowel: a, e, i, o, u across the table.
fn vowels(t: f64, k: usize) -> (f64, f64) {
    let scaled = t * (VOWELS.len() - 1) as f64;
    let first = (scaled as usize).min(VOWELS.len() - 2);
    let mix = scaled - first as f64;
    let freq = k as f64 * VOWEL_PITCH;
    let amp: f64 = VOWELS[first]
        .iter()
        .zip(&VOWELS[first + 1])
        .map(|(a, b)| {
            let lerp = |x: f64, y: f64| x + (y - x) * mix;
            let (centre, gain, width) = (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2));
            gain * (-((freq - centre) / width).powi(2)).exp()
        })
        .sum();
    let glottal = 0.05 / k as f64;
    // Alternate signs keep the cycle's peak low.
    let sign = if k.is_multiple_of(2) { -1.0 } else { 1.0 };
    (sign * (amp + glottal), 0.0)
}

/// A fundamental under a band of harmonics climbing from the 2nd to the 64th.
fn harmonic_sweep(t: f64, k: usize) -> (f64, f64) {
    let kf = k as f64;
    let centre = 2.0 + 62.0 * t;
    let width = 1.5 + centre * 0.12;
    let band = (-((kf - centre) / width).powi(2)).exp() / centre.sqrt();
    let fundamental = if k == 1 { 0.6 } else { 0.0 };
    (fundamental + band, 0.0)
}

/// A sine quantized from 32 levels down to 2.
fn digital_steps(t: f64, phase: f64) -> f64 {
    let levels = 32.0_f64.powf(1.0 - t).max(2.0).round();
    let sine = (phase * TAU).sin();
    ((sine * 0.5 + 0.5) * (levels - 1.0)).round() / (levels - 1.0) * 2.0 - 1.0
}

/// A saw restarted by the cycle, its own rate rising to 8 times.
fn hard_sync(t: f64, phase: f64) -> f64 {
    let ratio = 1.0 + 7.0 * t;
    let window = 1.0 - phase;
    (2.0 * (phase * ratio).fract() - 1.0) * window.sqrt()
}

/// A sine driven ever harder through a sine folder.
fn wavefold(t: f64, phase: f64) -> f64 {
    let gain = 1.0 + 7.0 * t;
    (FRAC_PI_2 * gain * (phase * TAU).sin()).sin()
}

/// Organ registrations, as levels of harmonics 1, 2, 3, 4, 5, 6, 8, 10, 12
/// and 16, from flute to full.
const DRAWBAR_HARMONICS: [usize; 10] = [1, 2, 3, 4, 5, 6, 8, 10, 12, 16];
const REGISTRATIONS: [[f64; 10]; 4] = [
    [1.0, 0.6, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 0.8, 0.7, 0.5, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0],
    [0.8, 1.0, 0.6, 0.8, 0.3, 0.5, 0.6, 0.0, 0.3, 0.0],
    [1.0, 1.0, 0.9, 1.0, 0.6, 0.8, 0.9, 0.5, 0.7, 0.6],
];

/// Drawbar registrations from flute to full.
fn drawbars(t: f64, k: usize) -> (f64, f64) {
    let Some(bar) = DRAWBAR_HARMONICS.iter().position(|&h| h == k) else {
        return (0.0, 0.0);
    };
    let scaled = t * (REGISTRATIONS.len() - 1) as f64;
    let first = (scaled as usize).min(REGISTRATIONS.len() - 2);
    let mix = scaled - first as f64;
    let level = REGISTRATIONS[first][bar]
        + (REGISTRATIONS[first + 1][bar] - REGISTRATIONS[first][bar]) * mix;
    (level / (1.0 + bar as f64 * 0.25), 0.0)
}

/// A saw through a comb whose notches spread as the table moves.
fn comb_sweep(t: f64, k: usize) -> (f64, f64) {
    let kf = k as f64;
    let spacing = 0.02 + 0.2 * t;
    let comb = 0.5 + 0.5 * (TAU * kf * spacing).cos();
    (2.0 / (PI * kf) * comb, 0.0)
}

#[cfg(test)]
pub(super) fn frame_samples(table: usize, frame: usize, level: usize) -> Vec<f32> {
    let len = PLAIN.lens[level];
    let cycle = tables()[table].cycle(frame, 0.0, level);
    (0..len)
        .map(|index| cycle.read(index as f64 / len as f64) as f32)
        .collect()
}

#[cfg(test)]
pub(super) fn top_harmonic(level: usize) -> usize {
    harmonics(level)
}
