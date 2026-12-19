//! Prism's own effects: Hyper, a stack of detuned, slowly drifting delay
//! voices that thickens a sound like extra unison, and the shaper behind
//! the extra distortion modes. Both run as processors in the effect rack.

use std::f64::consts::TAU;

use super::config::*;
use crate::builtin::dsp::DelayLine;
use crate::config::CHANNELS;
use crate::{ParamId, ProcessBlock, ProcessSetup, Processor};

/// Hyper's parameters, in id order.
pub(super) const HYPER_PARAMS: [&str; 4] = ["Rate", "Detune", "Unison", "Mix"];
const HYPER_RATE_ID: u32 = 0;
const HYPER_DETUNE_ID: u32 = 1;
const HYPER_UNISON_ID: u32 = 2;
const HYPER_MIX_ID: u32 = 3;

pub(super) struct Hyper {
    rate: f64,
    lines: [DelayLine; CHANNELS],
    phases: [f64; HYPER_VOICES],
    hz: f64,
    detune: f64,
    voices: usize,
    mix: f64,
}

impl Default for Hyper {
    fn default() -> Self {
        Self {
            rate: 48_000.0,
            lines: Default::default(),
            phases: std::array::from_fn(|voice| voice as f64 / HYPER_VOICES as f64),
            hz: 0.6,
            detune: 0.4,
            voices: 4,
            mix: 0.5,
        }
    }
}

impl Processor for Hyper {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        let frames = (HYPER_BUFFER_MS * 0.001 * self.rate) as usize + 2;
        for line in &mut self.lines {
            line.allocate(frames);
        }
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.phases = std::array::from_fn(|voice| voice as f64 / HYPER_VOICES as f64);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let voices = self.voices.clamp(1, HYPER_VOICES);
        let base = HYPER_BASE_MS * 0.001 * self.rate;
        let swing = HYPER_SWING_MS * 0.001 * self.rate * self.detune;
        let norm = 1.0 / (voices as f64).sqrt();
        for frame in 0..block.frames {
            let dry = [block.inputs[0][frame], block.inputs[1][frame]];
            let mut wet = [0.0_f64; CHANNELS];
            for voice in 0..voices {
                // Each voice drifts at its own rate, so the stack never lines up.
                let speed = 1.0 + voice as f64 * 0.13;
                self.phases[voice] += self.hz * speed / self.rate;
                self.phases[voice] -= self.phases[voice].floor();
                let delay = base * (1.0 + voice as f64 * 0.21)
                    + swing * (0.5 + 0.5 * (self.phases[voice] * TAU).sin());
                // Odd voices lean right, even ones left.
                let side = if voice % 2 == 0 { 0 } else { 1 };
                let pan = if voices == 1 { [1.0, 1.0] } else { [0.4, 0.4] };
                for (channel, sum) in wet.iter_mut().enumerate() {
                    let gain = if channel == side { 1.0 } else { pan[channel] };
                    *sum += f64::from(self.lines[channel].read_frac(delay as f32)) * gain;
                }
            }
            for (channel, line) in self.lines.iter_mut().enumerate() {
                line.push(dry[channel]);
            }
            for (channel, output) in block.outputs.iter_mut().enumerate() {
                let dry = f64::from(dry[channel]);
                output[frame] = (dry + (wet[channel] * norm - dry) * self.mix) as f32;
            }
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        match id.0 {
            HYPER_RATE_ID => self.hz = value.max(0.0),
            HYPER_DETUNE_ID => self.detune = value.clamp(0.0, 1.0),
            HYPER_UNISON_ID => self.voices = (value.max(1.0) as usize).min(HYPER_VOICES),
            HYPER_MIX_ID => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }
}

/// The shaper's parameters, in id order.
pub(super) const SHAPER_PARAMS: [&str; 3] = ["Mode", "Drive", "Mix"];
const SHAPER_MODE_ID: u32 = 0;
const SHAPER_DRIVE_ID: u32 = 1;
const SHAPER_MIX_ID: u32 = 2;

const MODE_TUBE: usize = 1;
const MODE_SOFT: usize = 2;
const MODE_HARD: usize = 3;
const MODE_DIODE: usize = 4;
const MODE_FOLD: usize = 5;
const MODE_SINE_FOLD: usize = 6;
const MODE_DOWNSAMPLE: usize = 7;
const MODE_LINEAR_FOLD: usize = 8;

#[derive(Default)]
pub(super) struct Shaper {
    mode: usize,
    /// Linear gain into the shaper.
    gain: f64,
    /// Drive as a share of its range, for the downsample mode.
    amount: f64,
    mix: f64,
    held: [f64; CHANNELS],
    hold_clock: f64,
}

impl Shaper {
    fn shape(&self, x: f64) -> f64 {
        let x = x * self.gain;
        match self.mode {
            MODE_TUBE => {
                // Asymmetric: the positive side clips sooner.
                let biased = x + 0.2;
                biased.tanh() - 0.2_f64.tanh()
            }
            MODE_SOFT => x / (1.0 + x.abs()),
            MODE_HARD => x.clamp(-1.0, 1.0),
            MODE_DIODE => {
                if x >= 0.0 {
                    1.0 - (-x).exp()
                } else {
                    -0.3 * (1.0 - x.exp())
                }
            }
            MODE_FOLD => {
                // Reflect off +-1 like a wave folder.
                let folded = (x + 1.0).rem_euclid(4.0);
                (folded - 2.0).abs() - 1.0
            }
            MODE_SINE_FOLD => (x * std::f64::consts::FRAC_PI_2).sin(),
            MODE_LINEAR_FOLD => {
                let wrapped = (x + 1.0).rem_euclid(2.0);
                wrapped - 1.0
            }
            _ => x,
        }
    }
}

impl Processor for Shaper {
    fn prepare(&mut self, _setup: &ProcessSetup) {}

    fn reset(&mut self) {
        self.held = [0.0; CHANNELS];
        self.hold_clock = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let hold = 1.0 + self.amount * (DOWNSAMPLE_MAX - 1.0);
        let mix = self.mix;
        for frame in 0..block.frames {
            let dry = [
                f64::from(block.inputs[0][frame]),
                f64::from(block.inputs[1][frame]),
            ];
            let wet = if self.mode == MODE_DOWNSAMPLE {
                self.hold_clock += 1.0;
                if self.hold_clock >= hold {
                    self.hold_clock -= hold;
                    self.held = dry;
                }
                self.held
            } else {
                dry.map(|x| self.shape(x))
            };
            for (channel, output) in block.outputs.iter_mut().enumerate() {
                output[frame] = (dry[channel] + (wet[channel] - dry[channel]) * mix) as f32;
            }
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        match id.0 {
            SHAPER_MODE_ID => self.mode = value.max(0.0) as usize,
            SHAPER_DRIVE_ID => {
                let db = value.clamp(0.0, MOD_DRIVE_DB);
                self.gain = 10_f64.powf(db / 20.0);
                self.amount = db / MOD_DRIVE_DB;
            }
            SHAPER_MIX_ID => self.mix = value.clamp(0.0, 1.0),
            _ => {}
        }
    }
}
