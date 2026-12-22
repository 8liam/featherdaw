//! The tonewheel bank and the keys that tap it. One phase accumulator per
//! wheel is shared by every key, as on the real thing: a key adds its
//! drawbar levels to the wheels it contacts, and the bank sums each wheel
//! once. Two keys that share a wheel never beat against each other.
//!
//! Each sounding wheel turns its sine and cosine by a fixed rotation per
//! frame, started afresh from the wheel's phase every chunk, so rounding
//! never builds up.

use std::f64::consts::TAU;

use super::config::*;
use super::params::*;
use crate::builtin::instrument::{Noise, decay, hz};

/// One cycle of a sine, read with linear interpolation. Allocated once,
/// outside the audio thread.
pub(super) struct SineTable(Box<[f64]>);

impl SineTable {
    pub(super) fn new() -> Self {
        Self(
            (0..=TABLE_SIZE)
                .map(|index| (index as f64 / TABLE_SIZE as f64 * TAU).sin())
                .collect(),
        )
    }

    /// The sine at `phase` cycles, for `phase` in 0 to 1.
    #[inline]
    pub(super) fn at(&self, phase: f64) -> f64 {
        let x = phase * TABLE_SIZE as f64;
        let index = (x as usize).min(TABLE_SIZE - 1);
        let near = self.0[index];
        near + (self.0[index + 1] - near) * (x - index as f64)
    }

    /// The cosine at `phase` cycles, for `phase` in 0 to 1.
    #[inline]
    pub(super) fn cos(&self, phase: f64) -> f64 {
        self.at((phase + 0.25).fract())
    }
}

/// The level of a drawbar at `position` 0 to 8: off at 0, full at 8, and
/// `DRAWBAR_STEP_DB` quieter for each step below.
pub(super) fn drawbar_level(position: f64) -> f64 {
    if position <= 0.0 {
        0.0
    } else {
        10f64.powf(-(DRAWBAR_MAX - position) * DRAWBAR_STEP_DB / 20.0)
    }
}

/// The wheel a key contacts `semitones` above itself. Pitches past either
/// end of the bank fold back by octaves, as the real wiring does.
pub(super) fn wheel(key: usize, semitones: i32) -> usize {
    let mut pitch = key as i32 + semitones;
    while pitch < LOWEST_WHEEL_KEY {
        pitch += 12;
    }
    while pitch > HIGHEST_WHEEL_KEY {
        pitch -= 12;
    }
    (pitch - LOWEST_WHEEL_KEY) as usize
}

/// One-pole low-pass coefficient for `cutoff`.
pub(super) fn lowpass(cutoff: f64, rate: f64) -> f64 {
    1.0 - (-TAU * cutoff.min(MAX_TONE * rate) / rate).exp()
}

/// Settings every key reads, worked out once per segment.
pub(super) struct Registration {
    levels: [f64; DRAWBARS],
    percussion: bool,
    perc_semitones: i32,
    perc_level: f64,
    perc_decay: f64,
    attack_step: f64,
    release_step: f64,
    click: f64,
    click_decay: f64,
    click_low: f64,
    click_high: f64,
    leak: f64,
}

impl Registration {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64) -> Self {
        let click = params[KEY_CLICK];
        let contact_ms = CONTACT_MS.0 + (CONTACT_MS.1 - CONTACT_MS.0) * click;
        let choice = |index: usize| params[index].round().clamp(0.0, 1.0) as usize;
        Self {
            levels: std::array::from_fn(|bar| {
                drawbar_level(params[DRAWBAR_FIRST + bar]) * BUS_GAIN
            }),
            percussion: params[PERCUSSION] >= 0.5,
            perc_semitones: PERC_SEMITONES[choice(PERC_HARMONIC)],
            perc_level: PERC_LEVEL[choice(PERC_VOLUME)] * BUS_GAIN,
            perc_decay: decay(PERC_DECAY_MS[choice(PERC_DECAY)], rate),
            attack_step: 1.0 / (contact_ms * 0.001 * rate).max(1.0),
            release_step: 1.0 / (RELEASE_MS * 0.001 * rate).max(1.0),
            click: click * CLICK_LEVEL,
            click_decay: decay(CLICK_MS, rate),
            click_low: lowpass(CLICK_BAND_HZ.1, rate),
            click_high: lowpass(CLICK_BAND_HZ.0, rate),
            leak: params[LEAKAGE] * LEAK_LEVEL,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Key {
    held: bool,
    /// How far the key's contacts are closed, 0 to 1.
    contact: f64,
}

/// How the bank turns its wheels into samples.
pub(super) trait Wheels: Send + Sync + 'static {
    /// Adds every sounding wheel to `out`, ramping each from its gain to
    /// its `target`, and moves every wheel's phase on by `out.len()`.
    fn spin(manual: &mut Manual, target: &[f64; WHEELS], table: &SineTable, out: &mut [f64]);
}

/// Rotating sines, a few wheels at a time.
pub(super) struct Rotating;

impl Wheels for Rotating {
    fn spin(manual: &mut Manual, target: &[f64; WHEELS], _table: &SineTable, out: &mut [f64]) {
        let length = out.len() as f64;
        let mut sounding = [0; WHEELS];
        let mut count = 0;
        for (wheel, (&start, &end)) in manual.gain.iter().zip(target).enumerate() {
            if start != 0.0 || end != 0.0 {
                sounding[count] = wheel;
                count += 1;
            }
        }
        for group in sounding[..count].chunks(LANES) {
            // Lanes past the last wheel stay silent: a zero sine stays zero.
            let mut sine = [0.0; LANES];
            let mut cosine = [0.0; LANES];
            let mut turn_cos = [1.0; LANES];
            let mut turn_sin = [0.0; LANES];
            let mut gain = [0.0; LANES];
            let mut slope = [0.0; LANES];
            for (lane, &wheel) in group.iter().enumerate() {
                (sine[lane], cosine[lane]) = (TAU * manual.phase[wheel]).sin_cos();
                [turn_cos[lane], turn_sin[lane]] = manual.turn[wheel];
                gain[lane] = manual.gain[wheel];
                slope[lane] = (target[wheel] - gain[lane]) / length;
            }
            for out in out.iter_mut() {
                let mut sum = 0.0;
                for lane in 0..LANES {
                    gain[lane] += slope[lane];
                    sum += gain[lane] * sine[lane];
                    let last = sine[lane];
                    sine[lane] = last * turn_cos[lane] + cosine[lane] * turn_sin[lane];
                    cosine[lane] = cosine[lane] * turn_cos[lane] - last * turn_sin[lane];
                }
                *out += sum;
            }
        }
        for ((phase, &step), (gain, &end)) in manual
            .phase
            .iter_mut()
            .zip(&manual.step)
            .zip(manual.gain.iter_mut().zip(target))
        {
            let moved = *phase + step * length;
            *phase = moved - moved.floor();
            *gain = end;
        }
    }
}

/// The sine table the bank read before [`Rotating`], one wheel at a time:
/// the old output, for tests.
#[cfg(test)]
pub(super) struct Tabled;

#[cfg(test)]
impl Wheels for Tabled {
    fn spin(manual: &mut Manual, target: &[f64; WHEELS], table: &SineTable, out: &mut [f64]) {
        let length = out.len() as f64;
        for wheel in 0..WHEELS {
            let step = manual.step[wheel];
            let start = manual.gain[wheel];
            let end = target[wheel];
            let mut phase = manual.phase[wheel];
            if start == 0.0 && end == 0.0 {
                phase += step * length;
                manual.phase[wheel] = phase - phase.floor();
                continue;
            }
            let slope = (end - start) / length;
            let mut gain = start;
            for out in out.iter_mut() {
                gain += slope;
                *out += gain * table.at(phase);
                phase += step;
                if phase >= 1.0 {
                    phase -= phase.floor();
                }
            }
            manual.phase[wheel] = phase;
            manual.gain[wheel] = end;
        }
    }
}

pub(super) struct Manual {
    keys: [Key; KEYS],
    held: usize,
    phase: [f64; WHEELS],
    step: [f64; WHEELS],
    /// Cosine and sine of each wheel's turn per frame.
    turn: [[f64; 2]; WHEELS],
    /// How much of each wheel passes, fading out near the Nyquist limit.
    keep: [f64; WHEELS],
    gain: [f64; WHEELS],
    tuning: [f64; 2],
    /// The shared percussion envelope, triggered only from all keys up.
    pub(super) perc_env: f64,
    click_env: f64,
    click_state: [f64; 2],
    noise: Noise,
}

impl Manual {
    pub(super) fn new() -> Self {
        Self {
            keys: [Key::default(); KEYS],
            held: 0,
            // Wheels spin from different angles, like a bank that was never
            // stopped.
            phase: std::array::from_fn(|wheel| (wheel as f64 * 0.618_034).fract()),
            step: [0.0; WHEELS],
            turn: [[1.0, 0.0]; WHEELS],
            keep: [0.0; WHEELS],
            gain: [0.0; WHEELS],
            tuning: [f64::NAN; 2],
            perc_env: 0.0,
            click_env: 0.0,
            click_state: [0.0; 2],
            noise: Noise::default(),
        }
    }

    /// Clears every key and envelope; the wheels keep spinning.
    pub(super) fn reset(&mut self) {
        self.keys = [Key::default(); KEYS];
        self.held = 0;
        self.gain = [0.0; WHEELS];
        self.perc_env = 0.0;
        self.click_env = 0.0;
        self.click_state = [0.0; 2];
    }

    /// Sets the wheel speeds for `tune` semitones (tuning and bend) at `rate`.
    pub(super) fn retune(&mut self, tune: f64, rate: f64) {
        if self.tuning == [tune, rate] {
            return;
        }
        self.tuning = [tune, rate];
        for (index, ((step, keep), turn)) in self
            .step
            .iter_mut()
            .zip(&mut self.keep)
            .zip(&mut self.turn)
            .enumerate()
        {
            let pitch = f64::from(LOWEST_WHEEL_KEY) + index as f64 + tune;
            *step = hz(pitch) / rate;
            *keep = ((WHEEL_LIMIT - *step) / WHEEL_FADE).clamp(0.0, 1.0);
            let (sin, cos) = (TAU * *step).sin_cos();
            *turn = [cos, sin];
        }
    }

    pub(super) fn note_on(&mut self, key: u8, registration: &Registration) {
        let key = &mut self.keys[usize::from(key).min(KEYS - 1)];
        if key.held {
            return;
        }
        // Single trigger: only a key pressed with every other key up
        // strikes the percussion.
        if self.held == 0 {
            self.perc_env = 1.0;
        }
        key.held = true;
        self.held += 1;
        self.click_env = self.click_env.max(registration.click);
    }

    pub(super) fn note_off(&mut self, key: u8, registration: &Registration) {
        let key = &mut self.keys[usize::from(key).min(KEYS - 1)];
        if key.held {
            key.held = false;
            self.held -= 1;
            self.click_env = self.click_env.max(registration.click * RELEASE_CLICK);
        }
    }

    pub(super) fn all_notes_off(&mut self) {
        for key in &mut self.keys {
            key.held = false;
        }
        self.held = 0;
    }

    /// The wheel levels at the end of the next `frames`, with the key
    /// contacts and percussion moved on by that much.
    fn targets(&mut self, registration: &Registration, frames: usize) -> [f64; WHEELS] {
        let length = frames as f64;
        self.perc_env *= registration.perc_decay.powi(frames as i32);
        if self.perc_env < SILENT {
            self.perc_env = 0.0;
        }
        let perc = registration.perc_level * self.perc_env;
        let mut target = [0.0; WHEELS];
        for (index, key) in self.keys.iter_mut().enumerate() {
            if !key.held && key.contact <= 0.0 {
                continue;
            }
            key.contact = if key.held {
                (key.contact + registration.attack_step * length).min(1.0)
            } else {
                (key.contact - registration.release_step * length).max(0.0)
            };
            let contact = key.contact;
            for (&level, &semitones) in registration.levels.iter().zip(&FOOTAGE_SEMITONES) {
                if level > 0.0 {
                    target[wheel(index, semitones)] += level * contact;
                }
            }
            if registration.percussion && perc > 0.0 {
                target[wheel(index, registration.perc_semitones)] += perc * contact;
            }
        }
        if registration.leak > 0.0 {
            let clean = target;
            for (index, &level) in clean.iter().enumerate() {
                if level <= 0.0 {
                    continue;
                }
                let bleed = level * registration.leak;
                let neighbours = [
                    index.checked_sub(1),
                    Some(index + 1),
                    index.checked_sub(COMPARTMENT_WHEELS),
                    Some(index + COMPARTMENT_WHEELS),
                ];
                for neighbour in neighbours.into_iter().flatten() {
                    if let Some(slot) = target.get_mut(neighbour) {
                        *slot += bleed;
                    }
                }
            }
        }
        for (target, keep) in target.iter_mut().zip(&self.keep) {
            *target *= keep;
        }
        target
    }

    /// Adds `out.len()` frames, at most `MIX_FRAMES`, of the bank to `out`,
    /// with its wheels spun by `W`.
    pub(super) fn render<W: Wheels>(
        &mut self,
        registration: &Registration,
        table: &SineTable,
        out: &mut [f64],
    ) {
        let target = self.targets(registration, out.len());
        W::spin(self, &target, table, out);
        if self.click_env > SILENT {
            let [low, high] = &mut self.click_state;
            for out in out.iter_mut() {
                let noise = self.noise.next();
                *low += (noise - *low) * registration.click_low;
                *high += (*low - *high) * registration.click_high;
                *out += (*low - *high) * self.click_env;
                self.click_env *= registration.click_decay;
            }
        } else {
            self.click_env = 0.0;
        }
        for value in &mut self.click_state {
            if value.abs() < FLUSH {
                *value = 0.0;
            }
        }
    }
}
