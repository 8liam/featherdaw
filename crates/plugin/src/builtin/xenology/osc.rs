//! A partial's oscillator: virtual-analog shapes with polyBLEP edges, a
//! seven-saw stack, the generated multisample-style waves and noise.

use super::config::*;
use super::waves::{SPECS, WaveBank};
use crate::builtin::instrument::{Noise, blep, oscillator, ratio, sine};

/// Detune of each Super Saw saw, as a share of the full spread.
const SAW_SPREAD: [f64; 7] = [-1.0, -0.62, -0.28, 0.0, 0.28, 0.62, 1.0];
const CENTRE_SAW: usize = 3;
/// Chiff noise falls by this much per millisecond.
const CHIFF_MS: f64 = 6.0;
/// Triangle wave value for the shared oscillator helper.
const SHARED_TRIANGLE: usize = 1;

/// Settings an oscillator reads each frame, worked out at control rate.
#[derive(Clone, Copy, Default)]
pub(super) struct OscFrame {
    pub(super) wave: usize,
    /// Phase increment in cycles per frame.
    pub(super) step: f64,
    pub(super) wave_mod: f64,
    /// Table band for `step`.
    pub(super) band: usize,
    /// Per-frame decay of the attack-to-body morph and the chiff.
    pub(super) morph: f64,
    pub(super) chiff: f64,
    /// One-pole coefficient of the noise colour.
    pub(super) color: f64,
    /// Phase increment of each Super Saw saw.
    saw_steps: [f64; 7],
}

impl OscFrame {
    pub(super) fn new(wave: usize, step: f64, wave_mod: f64, rate: f64) -> Self {
        let step = step.clamp(0.0, 0.49);
        let wave_mod = wave_mod.clamp(0.0, 1.0);
        let (morph, chiff) = match wave.checked_sub(WAVE_FIRST_TABLE) {
            Some(table) if table < TABLE_WAVES => (
                decay_per_frame(SPECS[table].morph_ms, rate),
                decay_per_frame(CHIFF_MS, rate),
            ),
            _ => (0.0, 0.0),
        };
        Self {
            wave,
            step,
            wave_mod,
            band: WaveBank::band(step),
            morph,
            chiff,
            color: 0.02 + 0.98 * wave_mod * wave_mod,
            saw_steps: if wave == WAVE_SUPER_SAW {
                SAW_SPREAD
                    .map(|spread| (step * ratio(spread * wave_mod * SUPER_SAW_DETUNE)).min(0.49))
            } else {
                [step; 7]
            },
        }
    }
}

/// Coefficient that falls to about 1/e over `ms`.
fn decay_per_frame(ms: f64, rate: f64) -> f64 {
    (-1.0 / (ms * 0.001 * rate).max(1.0)).exp()
}

#[derive(Clone, Copy)]
pub(super) struct Osc {
    phase: f64,
    saws: [f64; 7],
    noise: Noise,
    tint: f64,
    morph: f64,
    chiff: f64,
}

impl Osc {
    pub(super) fn new(seed: u32) -> Self {
        let mut noise = Noise::seeded(seed);
        let saws = std::array::from_fn(|_| 0.5 + 0.5 * noise.next());
        Self {
            phase: 0.0,
            saws,
            noise,
            tint: 0.0,
            morph: 1.0,
            chiff: 0.0,
        }
    }

    /// Starts a note: restarts the phase and the attack timbre.
    pub(super) fn start(&mut self, wave: usize) {
        self.phase = 0.0;
        self.morph = 1.0;
        self.chiff = match wave.checked_sub(WAVE_FIRST_TABLE) {
            Some(table) if table < TABLE_WAVES => SPECS[table].chiff,
            _ => 0.0,
        };
    }

    /// Hard sync: restarts the cycle.
    pub(super) fn sync(&mut self) {
        self.phase = 0.0;
        self.saws.fill(0.0);
    }

    /// One sample read `offset` cycles ahead of the phase (cross FM), then
    /// advances. Returns the sample and whether the cycle wrapped.
    pub(super) fn next(&mut self, frame: &OscFrame, offset: f64, bank: &WaveBank) -> (f64, bool) {
        let step = frame.step;
        let phase = if offset == 0.0 {
            self.phase
        } else {
            (self.phase + offset).rem_euclid(1.0)
        };
        let sample = match frame.wave {
            WAVE_SAW => 2.0 * phase - 1.0 - blep(phase, step),
            WAVE_SQUARE => {
                let width = 0.5 + (MAX_PULSE_WIDTH - 0.5) * frame.wave_mod;
                let raw = if phase < width { 1.0 } else { -1.0 };
                raw + blep(phase, step) - blep((phase - width).rem_euclid(1.0), step)
            }
            WAVE_TRIANGLE => oscillator(SHARED_TRIANGLE, phase, step, &mut self.noise),
            WAVE_SINE => sine(phase),
            WAVE_SUPER_SAW => self.super_saw(&frame.saw_steps, offset),
            WAVE_NOISE => {
                let white = self.noise.next();
                self.tint += (white - self.tint) * frame.color;
                self.tint * (1.0 + 2.0 * (1.0 - frame.color))
            }
            wave => {
                let (attack, body) = bank.read(wave - WAVE_FIRST_TABLE, frame.band, phase);
                let bright = self.morph.max(frame.wave_mod * 0.5);
                self.morph *= frame.morph;
                let chiff = self.chiff * self.noise.next();
                self.chiff *= frame.chiff;
                body + (attack - body) * bright + chiff
            }
        };
        self.phase += step;
        let wrapped = self.phase >= 1.0;
        if wrapped {
            self.phase -= 1.0;
        }
        (sample, wrapped)
    }

    fn super_saw(&mut self, steps: &[f64; 7], offset: f64) -> f64 {
        let mut sum = 0.0;
        for (index, (saw, &saw_step)) in self.saws.iter_mut().zip(steps).enumerate() {
            let phase = (*saw + offset).rem_euclid(1.0);
            let value = 2.0 * phase - 1.0 - blep(phase, saw_step);
            let gain = if index == CENTRE_SAW {
                1.0
            } else {
                SUPER_SAW_SIDE
            };
            sum += value * gain;
            *saw = (*saw + saw_step).fract();
        }
        sum / (1.0 + 6.0 * SUPER_SAW_SIDE).sqrt()
    }
}
