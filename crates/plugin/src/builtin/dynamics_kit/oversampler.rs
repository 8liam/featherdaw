//! Linear-phase 2x and 4x oversampling with polyphase halfband filters.
//!
//! A halfband filter has `2P + 1` taps whose centre tap is 1/2 and whose
//! other even taps are zero, so each stage only multiplies the `P` odd taps.
//! With `P` even, one 2x up-and-down round trip delays the signal by exactly
//! `P` frames at the stage's input rate, and the 4x cascade by `P + P / 2`.

use super::config::{
    BLACKMAN_A0, BLACKMAN_A1, BLACKMAN_A2, HALFBAND_ODD_TAPS, HALFBAND_ROUND_TRIP,
};
use crate::builtin::dsp::PI;

const P: usize = HALFBAND_ODD_TAPS;
const HALF: usize = P / 2;

/// The odd taps `h[2j + 1]` of a Blackman-windowed halfband, scaled so they
/// add up to one half (unity gain on both polyphase branches).
fn odd_taps() -> [f32; P] {
    let length = (2 * P + 1) as f64;
    let mut taps = [0.0_f64; P];
    for (j, tap) in taps.iter_mut().enumerate() {
        let k = (2 * j + 1) as f64;
        let offset = (k - P as f64) / 2.0;
        let sinc = (PI * offset).sin() / (PI * offset);
        let phase = 2.0 * PI * k / (length - 1.0);
        let window = BLACKMAN_A0 - BLACKMAN_A1 * phase.cos() + BLACKMAN_A2 * (2.0 * phase).cos();
        *tap = 0.5 * sinc * window;
    }
    let sum: f64 = taps.iter().sum();
    let mut out = [0.0_f32; P];
    for (out, tap) in out.iter_mut().zip(taps) {
        *out = (tap * 0.5 / sum) as f32;
    }
    out
}

/// The last `N` values pushed, newest first, readable as one slice.
#[derive(Clone, Copy)]
struct History<const N: usize, const TWICE: usize> {
    values: [f32; TWICE],
    newest: usize,
}

impl<const N: usize, const TWICE: usize> History<N, TWICE> {
    const fn new() -> Self {
        Self {
            values: [0.0; TWICE],
            newest: 0,
        }
    }

    #[inline]
    fn push(&mut self, value: f32) {
        self.newest = (self.newest + N - 1) % N;
        self.values[self.newest] = value;
        self.values[self.newest + N] = value;
    }

    /// `window()[j]` is the value pushed `j` pushes ago.
    #[inline]
    fn window(&self) -> &[f32] {
        &self.values[self.newest..self.newest + N]
    }
}

#[inline]
fn dot(taps: &[f32; P], values: &[f32]) -> f32 {
    taps.iter()
        .zip(values)
        .map(|(tap, value)| tap * value)
        .sum()
}

/// One channel of a 2x interpolator.
#[derive(Clone, Copy)]
struct Up2 {
    input: History<P, { 2 * P }>,
}

impl Up2 {
    const fn new() -> Self {
        Self {
            input: History::new(),
        }
    }

    /// Two output samples for one input sample.
    #[inline]
    fn process(&mut self, taps: &[f32; P], input: f32) -> [f32; 2] {
        self.input.push(input);
        let window = self.input.window();
        [window[HALF], 2.0 * dot(taps, window)]
    }
}

/// One channel of a 2x decimator.
#[derive(Clone, Copy)]
struct Down2 {
    even: History<{ HALF + 1 }, { 2 * (HALF + 1) }>,
    odd: History<P, { 2 * P }>,
}

impl Down2 {
    const fn new() -> Self {
        Self {
            even: History::new(),
            odd: History::new(),
        }
    }

    /// One output sample for two input samples.
    #[inline]
    fn process(&mut self, taps: &[f32; P], pair: [f32; 2]) -> f32 {
        self.even.push(pair[0]);
        let output = 0.5 * self.even.window()[HALF] + dot(taps, self.odd.window());
        self.odd.push(pair[1]);
        output
    }
}

/// How many times the rate goes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::builtin) enum Factor {
    One,
    Two,
    Four,
}

impl Factor {
    /// Frames of delay the round trip adds at the base rate.
    pub(in crate::builtin) const fn latency(self) -> usize {
        match self {
            Self::One => 0,
            Self::Two => HALFBAND_ROUND_TRIP,
            Self::Four => HALFBAND_ROUND_TRIP + HALFBAND_ROUND_TRIP / 2,
        }
    }
}

/// One channel of oversampled processing. Allocation free.
#[derive(Clone, Copy)]
pub(in crate::builtin) struct Oversampler {
    taps: [f32; P],
    outer_up: Up2,
    outer_down: Down2,
    inner_up: Up2,
    inner_down: Down2,
}

impl Oversampler {
    pub(in crate::builtin) fn new() -> Self {
        Self {
            taps: odd_taps(),
            outer_up: Up2::new(),
            outer_down: Down2::new(),
            inner_up: Up2::new(),
            inner_down: Down2::new(),
        }
    }

    pub(in crate::builtin) fn reset(&mut self) {
        let taps = self.taps;
        *self = Self {
            taps,
            outer_up: Up2::new(),
            outer_down: Down2::new(),
            inner_up: Up2::new(),
            inner_down: Down2::new(),
        };
    }

    /// Runs `shape` on `input` at `factor` times the rate.
    #[inline]
    pub(in crate::builtin) fn process(
        &mut self,
        factor: Factor,
        input: f32,
        mut shape: impl FnMut(f32) -> f32,
    ) -> f32 {
        let taps = &self.taps;
        match factor {
            Factor::One => shape(input),
            Factor::Two => {
                let [a, b] = self.outer_up.process(taps, input);
                self.outer_down.process(taps, [shape(a), shape(b)])
            }
            Factor::Four => {
                let mut halves = [0.0; 2];
                for (half, sample) in halves.iter_mut().zip(self.outer_up.process(taps, input)) {
                    let [a, b] = self.inner_up.process(taps, sample);
                    *half = self.inner_down.process(taps, [shape(a), shape(b)]);
                }
                self.outer_down.process(taps, halves)
            }
        }
    }
}
