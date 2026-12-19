//! Prism's per-voice filters: state-variable low, high, band, notch and
//! peak (12 and 24 dB), feedback combs, a vowel formant bank and a
//! saturating ladder low-pass, with drive, fat, mix and pan, routed per
//! sound source.

use std::f64::consts::PI;

use super::config::*;
use super::patch::FilterPatch;
use crate::config::CHANNELS;

/// A state-variable filter (topology-preserving form) for one channel.
#[derive(Clone, Copy, Default)]
struct Svf {
    band: f64,
    low: f64,
}

#[derive(Clone, Copy, Default)]
struct SvfCoefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    damping: f64,
}

impl SvfCoefficients {
    fn new(cutoff: f64, resonance: f64, rate: f64) -> Self {
        let damping = DAMPING_OPEN + (DAMPING_RESONANT - DAMPING_OPEN) * resonance.clamp(0.0, 1.0);
        Self::damped(cutoff, damping, rate)
    }

    fn damped(cutoff: f64, damping: f64, rate: f64) -> Self {
        let g = (PI * cutoff / rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + damping));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            damping,
        }
    }
}

/// Low, band and high outputs of one step.
struct SvfOut {
    low: f64,
    band: f64,
    high: f64,
}

impl Svf {
    #[inline]
    fn tick(&mut self, input: f64, c: &SvfCoefficients) -> SvfOut {
        let v3 = input - self.low;
        let v1 = c.a1 * self.band + c.a2 * v3;
        let v2 = self.low + c.a2 * self.band + c.a3 * v3;
        self.band = 2.0 * v1 - self.band;
        self.low = 2.0 * v2 - self.low;
        let high = input - c.damping * v1 - v2;
        SvfOut {
            low: v2,
            band: v1,
            high,
        }
    }

    /// One 12 dB stage of `kind`.
    #[inline]
    fn next(&mut self, input: f64, c: &SvfCoefficients, kind: usize) -> f64 {
        let out = self.tick(input, c);
        match kind {
            FILTER_LOW => out.low,
            FILTER_HIGH => out.high,
            FILTER_BAND => out.band,
            FILTER_NOTCH => out.low + out.high,
            _ => input,
        }
    }
}

/// A feedback comb tuned to the cutoff. The buffer is allocated once, when
/// the voice is built.
struct Comb {
    buffer: Box<[f32]>,
    write: usize,
}

impl Default for Comb {
    fn default() -> Self {
        Self {
            buffer: vec![0.0; COMB_LEN].into_boxed_slice(),
            write: 0,
        }
    }
}

impl Comb {
    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }

    /// Negative `feedback` gives the hollow, odd-harmonic comb.
    fn next(&mut self, input: f64, delay: f64, feedback: f64) -> f64 {
        let whole = delay as usize;
        let fraction = delay - whole as f64;
        let read =
            |offset: usize| f64::from(self.buffer[(self.write + COMB_LEN - offset) % COMB_LEN]);
        let delayed = read(whole) + (read(whole + 1) - read(whole)) * fraction;
        let output = input + feedback * delayed;
        self.buffer[self.write] = output as f32;
        self.write = (self.write + 1) % COMB_LEN;
        output * (1.0 - feedback.abs() * 0.5)
    }
}

/// A soft clipper: unity at zero, approaching 1.0.
#[inline]
fn soft(x: f64) -> f64 {
    x / (1.0 + x.abs())
}

/// Coefficients of one filter for one control block.
#[derive(Clone, Copy, Default)]
pub(super) struct FilterBlock {
    pub(super) on: bool,
    kind: usize,
    svf: SvfCoefficients,
    /// The three formant bands.
    formant: [SvfCoefficients; 3],
    comb_delay: f64,
    comb_feedback: f64,
    drive: f64,
    /// Linear boost of the peak filter, less one.
    peak: f64,
    /// Ladder one-pole gain and feedback.
    ladder_g: f64,
    ladder_k: f64,
    fat: f64,
    mix: f64,
    /// Left and right gain of the filter's pan; `None` while centred.
    balance: Option<[f64; CHANNELS]>,
}

/// Per-block modulation of one filter.
#[derive(Clone, Copy, Default)]
pub(super) struct FilterMods {
    pub(super) cutoff: f64,
    pub(super) resonance: f64,
    pub(super) drive: f64,
    pub(super) mix: f64,
    pub(super) pan: f64,
}

impl FilterBlock {
    pub(super) fn new(patch: &FilterPatch, key: f64, mods: &FilterMods, rate: f64) -> Self {
        let semitones = (key - TRACKING_KEY) * patch.key + mods.cutoff * MOD_CUTOFF_SEMITONES;
        let cutoff = (patch.cutoff * (semitones / SEMITONES_PER_OCTAVE).exp2())
            .clamp(MIN_CUTOFF_HZ, rate * MAX_CUTOFF_RATIO);
        let resonance = (patch.resonance + mods.resonance).clamp(0.0, 1.0);
        let drive = if mods.drive == 0.0 {
            patch.drive
        } else {
            (patch.drive + mods.drive).clamp(0.0, 1.0)
        };
        let mix = if mods.mix == 0.0 {
            patch.mix
        } else {
            (patch.mix + mods.mix).clamp(0.0, 1.0)
        };
        let pan = (patch.pan + mods.pan).clamp(-1.0, 1.0);
        let mut block = Self {
            on: patch.on,
            kind: patch.kind,
            svf: SvfCoefficients::new(cutoff, resonance, rate),
            comb_delay: (rate / cutoff).clamp(2.0, (COMB_LEN - 2) as f64),
            comb_feedback: resonance * COMB_MAX_FEEDBACK,
            drive: 1.0 + drive * DRIVE_MAX_GAIN,
            fat: patch.fat,
            mix,
            balance: (pan != 0.0).then(|| [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)]),
            ..Self::default()
        };
        match patch.kind {
            FILTER_COMB_NEGATIVE => block.comb_feedback = -block.comb_feedback,
            FILTER_PEAK => {
                let db = PEAK_DB.0 + (PEAK_DB.1 - PEAK_DB.0) * resonance;
                block.peak = 10_f64.powf(db / 20.0) - 1.0;
            }
            FILTER_FORMANT => block.formant = formants(cutoff, resonance, rate),
            FILTER_LADDER => {
                let g = (PI * cutoff / rate).tan();
                block.ladder_g = g / (1.0 + g);
                block.ladder_k = resonance * LADDER_MAX_FEEDBACK;
            }
            _ => {}
        }
        block
    }
}

/// Three vowel bands: the cutoff sweeps through a, e, i, o and u.
fn formants(cutoff: f64, resonance: f64, rate: f64) -> [SvfCoefficients; 3] {
    let place = ((cutoff / MIN_CUTOFF_HZ).log2() / FORMANT_SPAN_OCTAVES).clamp(0.0, 1.0)
        * (VOWELS.len() - 1) as f64;
    let index = (place as usize).min(VOWELS.len() - 2);
    let fraction = place - index as f64;
    let damping = FORMANT_DAMPING.0 + (FORMANT_DAMPING.1 - FORMANT_DAMPING.0) * resonance;
    std::array::from_fn(|band| {
        let (from, to) = (VOWELS[index][band], VOWELS[index + 1][band]);
        let hz = (from + (to - from) * fraction).min(rate * MAX_CUTOFF_RATIO);
        SvfCoefficients::damped(hz, damping, rate)
    })
}

/// Memory of one filter on one channel.
#[derive(Default)]
struct FilterState {
    /// Main stage, second 24 dB stage and the third formant band.
    svf: [Svf; 3],
    comb: Comb,
    /// Four ladder stages, then the last output for feedback.
    ladder: [f64; 5],
}

/// Per-voice filter memory: one state per filter and channel.
#[derive(Default)]
pub(super) struct Filters {
    state: [[FilterState; CHANNELS]; FILTERS],
}

/// One channel of a voice's mix, split by route.
pub(super) type Buses = [f64; ROUTES];

impl Filters {
    pub(super) fn clear(&mut self) {
        for state in self.state.iter_mut().flatten() {
            state.svf = Default::default();
            state.ladder = Default::default();
            state.comb.clear();
        }
    }

    fn one(&mut self, index: usize, channel: usize, input: f64, block: &FilterBlock) -> f64 {
        let state = &mut self.state[index][channel];
        // Gain into a soft knee: unity while the drive is off.
        let driven = input * block.drive / (1.0 + input.abs() * (block.drive - 1.0));
        let mut out = match block.kind {
            FILTER_COMB | FILTER_COMB_NEGATIVE => {
                state
                    .comb
                    .next(driven, block.comb_delay, block.comb_feedback)
            }
            FILTER_LOW_24 | FILTER_HIGH_24 | FILTER_BAND_24 => {
                let kind = block.kind - FILTER_LOW_24;
                let first = state.svf[0].next(driven, &block.svf, kind);
                state.svf[1].next(first, &block.svf, kind)
            }
            FILTER_PEAK => {
                driven + block.peak * block.svf.damping * state.svf[0].tick(driven, &block.svf).band
            }
            FILTER_FORMANT => {
                let mut sum = 0.0;
                for ((svf, c), gain) in state.svf.iter_mut().zip(&block.formant).zip(FORMANT_GAINS)
                {
                    sum += gain * c.damping * svf.tick(driven, c).band;
                }
                sum
            }
            FILTER_LADDER => {
                let [s1, s2, s3, s4, last] = &mut state.ladder;
                let mut signal = soft(driven * LADDER_INPUT_GAIN - block.ladder_k * *last);
                for stage in [s1, s2, s3, s4] {
                    let v = (signal - *stage) * block.ladder_g;
                    signal = v + *stage;
                    *stage = signal + v;
                }
                *last = signal;
                signal * (1.0 + block.ladder_k * 0.25) / LADDER_INPUT_GAIN
            }
            kind => state.svf[0].next(driven, &block.svf, kind),
        };
        if block.fat > 0.0 {
            let thick = soft(out * (1.0 + FAT_GAIN)) / soft(1.0 + FAT_GAIN);
            out += block.fat * (thick - out);
        }
        if block.mix < 1.0 {
            out = input + (out - input) * block.mix;
        }
        if let Some(balance) = block.balance {
            out *= balance[channel];
        }
        out
    }

    /// Both filters per Filter Routing, the original path.
    pub(super) fn run(
        &mut self,
        channel: usize,
        input: f64,
        blocks: &[FilterBlock; FILTERS],
        parallel: bool,
    ) -> f64 {
        if parallel {
            let mut sum = 0.0;
            let mut any = false;
            for (index, block) in blocks.iter().enumerate() {
                if block.on {
                    sum += self.one(index, channel, input, block);
                    any = true;
                }
            }
            if any { sum } else { input }
        } else {
            let mut signal = input;
            for (index, block) in blocks.iter().enumerate() {
                if block.on {
                    signal = self.one(index, channel, signal, block);
                }
            }
            signal
        }
    }

    /// Each route through its filters. In serial routing Filter 1 feeds
    /// Filter 2; in parallel each filter hears its own sources plus Both.
    /// A source routed to a switched-off filter passes dry.
    pub(super) fn run_routed(
        &mut self,
        channel: usize,
        buses: &Buses,
        blocks: &[FilterBlock; FILTERS],
        parallel: bool,
    ) -> f64 {
        let both = buses[ROUTE_BOTH];
        let only = [buses[ROUTE_F1], buses[ROUTE_F2]];
        let mut out = buses[ROUTE_DIRECT];
        if parallel {
            if !blocks.iter().any(|block| block.on) {
                return out + both + only[0] + only[1];
            }
            for (index, block) in blocks.iter().enumerate() {
                if block.on {
                    out += self.one(index, channel, both + only[index], block);
                } else {
                    out += only[index];
                }
            }
            out
        } else {
            let mut signal = both + only[0];
            for (index, block) in blocks.iter().enumerate() {
                if index > 0 {
                    signal += only[index];
                }
                if block.on {
                    signal = self.one(index, channel, signal, block);
                }
            }
            out + signal
        }
    }
}
