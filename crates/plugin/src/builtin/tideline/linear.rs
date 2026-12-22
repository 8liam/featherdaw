//! The linear-phase path: overlap-save convolution with a zero-phase kernel
//! drawn from the bands' magnitudes. The kernel is redrawn every hop while
//! a band moves, and two hops' kernels are cross-faded, so dynamic bands
//! work here too.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use super::band::KernelBand;
use super::config::*;
use super::design::phi;
use crate::config::CHANNELS;

/// Bands of the kernel in use, to tell when it must be redrawn.
type KernelKey = [Option<KernelBand>; BANDS];

pub(super) struct LinearPhase {
    rate: f64,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    size: usize,
    taps: usize,
    /// Half of the window over the taps, from the centre out: flat, then
    /// `LINEAR_TAPER` of it falling as a cosine. The flat part keeps low, steep
    /// curves accurate.
    window: Vec<f32>,
    /// `sin^2(w/2)` of every bin.
    phis: Vec<f64>,
    /// The last `size` input frames of mid and side.
    history: [Vec<f32>; CHANNELS],
    /// The hop being played.
    ready: [Vec<f32>; CHANNELS],
    /// Frames into the current hop.
    position: usize,
    /// Zero-phase, so real, spectra of the kernels.
    kernels: [Vec<f32>; CHANNELS],
    fresh: [Vec<f32>; CHANNELS],
    key: Option<KernelKey>,
    /// Dynamic gains of the last hops, newest at `gain_at`.
    gains: [[f32; BANDS]; GAIN_HISTORY],
    gain_at: usize,
    power: [Vec<f64>; CHANNELS],
    time: Vec<f32>,
    bins: Vec<Complex<f32>>,
    product: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
}

fn pair(length: usize) -> [Vec<f32>; CHANNELS] {
    [vec![0.0; length], vec![0.0; length]]
}

/// The window `n` frames from the centre of a kernel `half` frames long on
/// each side.
fn taper(n: usize, half: usize) -> f32 {
    let edge = 1.0 - n as f64 / half as f64;
    if edge >= LINEAR_TAPER {
        return 1.0;
    }
    (0.5 - 0.5 * (std::f64::consts::PI * edge / LINEAR_TAPER).cos()) as f32
}

impl LinearPhase {
    /// Allocates for `rate`.
    pub(super) fn new(rate: f64) -> Self {
        let taps = if rate > LINEAR_BASE_RATE {
            LINEAR_TAPS * 2
        } else {
            LINEAR_TAPS
        };
        let size = taps * 2;
        let mut planner = RealFftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let count = size / 2 + 1;
        let scratch = forward.get_scratch_len().max(inverse.get_scratch_len());
        Self {
            window: (0..taps / 2).map(|n| taper(n, taps / 2)).collect(),
            phis: (0..count).map(|bin| phi(bin as f64, size as f64)).collect(),
            history: pair(size),
            ready: pair(LINEAR_HOP),
            position: 0,
            kernels: pair(count),
            fresh: pair(count),
            key: None,
            gains: [[0.0; BANDS]; GAIN_HISTORY],
            gain_at: 0,
            power: [vec![1.0; count], vec![1.0; count]],
            time: vec![0.0; size],
            bins: vec![Complex::default(); count],
            product: vec![Complex::default(); count],
            scratch: vec![Complex::default(); scratch],
            rate,
            forward,
            inverse,
            size,
            taps,
        }
    }

    /// Frames the path delays the signal.
    pub(super) fn latency(&self) -> usize {
        self.taps / 2 + LINEAR_HOP
    }

    pub(super) fn reset(&mut self) {
        for plane in self.history.iter_mut().chain(&mut self.ready) {
            plane.fill(0.0);
        }
        self.position = 0;
        self.key = None;
        self.gains = [[0.0; BANDS]; GAIN_HISTORY];
        self.gain_at = 0;
    }

    /// Frames that fit before the next kernel is needed.
    pub(super) fn room(&self) -> usize {
        LINEAR_HOP - self.position
    }

    /// Takes one frame of mid and side and returns the delayed result.
    #[inline]
    pub(super) fn push(&mut self, frame: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let write = self.size - LINEAR_HOP + self.position;
        let mut out = [0.0; CHANNELS];
        for plane in 0..CHANNELS {
            self.history[plane][write] = frame[plane] as f32;
            out[plane] = f64::from(self.ready[plane][self.position]);
        }
        self.position += 1;
        out
    }

    /// Whether a whole hop is in and `render` is due.
    pub(super) fn full(&self) -> bool {
        self.position == LINEAR_HOP
    }

    /// Renders the next hop. `gains` are the bands' dynamic gains now, and
    /// `band` describes a band at a given dynamic gain.
    pub(super) fn render(
        &mut self,
        gains: [f32; BANDS],
        band: impl Fn(usize, f32) -> Option<KernelBand>,
    ) {
        // The audio of this hop came in half a kernel ago; so did its gains.
        self.gain_at = (self.gain_at + 1) % GAIN_HISTORY;
        self.gains[self.gain_at] = gains;
        let behind = self.taps / 2 / LINEAR_HOP;
        let past = self.gains[(self.gain_at + GAIN_HISTORY - behind) % GAIN_HISTORY];
        let key: KernelKey = std::array::from_fn(|index| band(index, past[index]));

        let first = self.key.is_none();
        let moved = self.key != Some(key);
        if moved {
            self.draw(&key);
            self.key = Some(key);
            if first {
                std::mem::swap(&mut self.kernels, &mut self.fresh);
            }
        }
        for plane in 0..CHANNELS {
            self.convolve(plane, moved && !first);
        }
        if moved && !first {
            std::mem::swap(&mut self.kernels, &mut self.fresh);
        }
        for history in &mut self.history {
            history.copy_within(LINEAR_HOP.., 0);
        }
        self.position = 0;
    }

    /// Draws the kernels of `bands` into `fresh`.
    fn draw(&mut self, bands: &KernelKey) {
        for power in &mut self.power {
            power.fill(1.0);
        }
        for band in bands.iter().flatten() {
            let stages = band.curve.stages();
            let sections = band.curve.sections(self.rate);
            let powers = sections.map(|section| section.power());
            let used = band.channel.planes();
            for (bin, phi) in self.phis.iter().enumerate() {
                let mut power: f64 = powers[..stages]
                    .iter()
                    .map(|power| power.at(*phi))
                    .product();
                if band.fade < 1.0 {
                    power = (1.0 + (power.sqrt() - 1.0) * band.fade).powi(2);
                }
                for (plane, used) in self.power.iter_mut().zip(used) {
                    if used {
                        plane[bin] *= power;
                    }
                }
            }
        }
        let same = bands
            .iter()
            .flatten()
            .all(|band| band.channel == Channel::Stereo);
        self.shorten(0);
        if same {
            let [mid, side] = &mut self.fresh;
            side.copy_from_slice(mid);
        } else {
            self.shorten(1);
        }
    }

    /// Cuts the impulse response of a drawn magnitude to the taps, so the
    /// convolution does not wrap around.
    fn shorten(&mut self, plane: usize) {
        for (bin, power) in self.bins.iter_mut().zip(&self.power[plane]) {
            *bin = Complex::new(power.sqrt() as f32, 0.0);
        }
        // The lengths match by construction, so the transforms cannot fail.
        let _ =
            self.inverse
                .process_with_scratch(&mut self.bins, &mut self.time, &mut self.scratch);
        let (size, half) = (self.size, self.taps / 2);
        let scale = 1.0 / size as f32;
        self.time[half..=size - half].fill(0.0);
        self.time[0] *= scale;
        for (n, weight) in self.window.iter().enumerate().skip(1) {
            self.time[n] *= weight * scale;
            self.time[size - n] *= weight * scale;
        }
        let _ =
            self.forward
                .process_with_scratch(&mut self.time, &mut self.bins, &mut self.scratch);
        for (kernel, bin) in self.fresh[plane].iter_mut().zip(&self.bins) {
            *kernel = bin.re;
        }
    }

    /// Filters one plane's newest hop into `ready`, fading from the old
    /// kernel to the fresh one when `fade` is set.
    fn convolve(&mut self, plane: usize, fade: bool) {
        self.time.copy_from_slice(&self.history[plane]);
        let _ =
            self.forward
                .process_with_scratch(&mut self.time, &mut self.bins, &mut self.scratch);
        self.apply(plane, false);
        let end = self.size - self.taps / 2;
        let hop = end - LINEAR_HOP..end;
        self.ready[plane].copy_from_slice(&self.time[hop.clone()]);
        if fade {
            self.apply(plane, true);
            let new = &self.time[hop];
            for (n, (out, new)) in self.ready[plane].iter_mut().zip(new).enumerate() {
                let share = (n + 1) as f32 / LINEAR_HOP as f32;
                *out += (new - *out) * share;
            }
        }
    }

    /// Multiplies the input spectrum by a kernel, back into `time`.
    fn apply(&mut self, plane: usize, fresh: bool) {
        let kernels = if fresh { &self.fresh } else { &self.kernels };
        let scale = 1.0 / self.size as f32;
        for ((out, bin), gain) in self.product.iter_mut().zip(&self.bins).zip(&kernels[plane]) {
            *out = bin * (gain * scale);
        }
        let _ =
            self.inverse
                .process_with_scratch(&mut self.product, &mut self.time, &mut self.scratch);
    }
}
