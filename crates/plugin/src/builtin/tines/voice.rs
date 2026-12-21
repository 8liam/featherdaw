//! One struck tine: a tine and its tonebar ringing together, an
//! electromagnetic pickup in front of the tine, a hammer strike and a
//! damper on release.

use std::f64::consts::TAU;

use super::config::*;
use super::params::*;
use crate::builtin::instrument::{Noise, decay, hz, ratio, sine};

/// Settings every voice reads, worked out once per segment.
#[derive(Clone, Copy)]
pub(super) struct Shared {
    pub rate: f64,
    pub tune: f64,
    pub bend: f64,
    pub tine: f64,
    pub bark: f64,
    pub bias: f64,
    pub bell: f64,
    pub bell_decay_ms: f64,
    pub hammer: f64,
    pub velocity: f64,
    pub decay_ms: f64,
    pub release: f64,
    pub release_noise: f64,
    pub hammer_decay: f64,
    pub damper_decay: f64,
    pub damper_lowpass: f64,
    pub attack_step: f64,
    pub dc_coef: f64,
}

impl Shared {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64, bend: f64) -> Self {
        Self {
            rate,
            tune: params[TUNE],
            bend,
            tine: params[TINE],
            bark: params[BARK],
            bias: params[PICKUP] * PICKUP_BIAS,
            bell: params[BELL],
            bell_decay_ms: params[BELL_DECAY],
            hammer: params[HAMMER],
            velocity: params[VELOCITY],
            decay_ms: params[DECAY],
            release: decay(params[RELEASE], rate),
            release_noise: params[RELEASE_NOISE],
            hammer_decay: decay(HAMMER_MS, rate),
            damper_decay: decay(DAMPER_MS, rate),
            damper_lowpass: lowpass(DAMPER_HZ, rate),
            attack_step: 1.0 / (ATTACK_MS * 0.001 * rate).max(1.0),
            dc_coef: (-TAU * DC_HZ / rate).exp(),
        }
    }
}

/// The pickup's response to the tine's displacement `x`: a soft curve
/// driven harder by `drive` and read off-centre by `bias`, so a hard
/// strike barks and an off-centre pickup adds even harmonics. Unity gain
/// for small swings at any setting.
#[derive(Clone, Copy, Default)]
pub(super) struct Pickup {
    drive: f64,
    bias: f64,
    rest: f64,
    norm: f64,
}

impl Pickup {
    pub(super) fn new(bark: f64, bias: f64, velocity: f64) -> Self {
        let drive = 1.0 + bark * BARK_GAIN * velocity.powf(BARK_CURVE);
        let rest = bias.tanh();
        let slope = 1.0 - rest * rest;
        Self {
            drive,
            bias,
            rest,
            norm: 1.0 / (slope * drive.tanh()),
        }
    }

    pub(super) fn read(&self, x: f64) -> f64 {
        ((self.drive * x + self.bias).tanh() - self.rest) * self.norm
    }
}

/// The tine's struck waveform at `phase` cycles, before its envelopes: the
/// pickup over the tine and bell, mixed with the tonebar. The editor draws
/// one cycle of it.
pub(super) fn strike(pickup: &Pickup, tine: f64, bell: f64, phase: f64, bell_phase: f64) -> f64 {
    let picked = pickup.read(sine(phase) + bell * sine(bell_phase));
    tine * picked + (1.0 - tine) * sine(phase)
}

/// One-pole low-pass coefficient for `cutoff`.
pub(super) fn lowpass(cutoff: f64, rate: f64) -> f64 {
    1.0 - (-TAU * cutoff.min(MAX_TONE * rate) / rate).exp()
}

/// How much of a partial at `step` cycles per frame stays, fading out
/// below the limit so nothing folds back.
fn below_limit(step: f64) -> f64 {
    ((PARTIAL_LIMIT - step) / PARTIAL_FADE).clamp(0.0, 1.0)
}

/// Decay time at `key`: halving every `DECAY_HALVING_KEYS` above middle C.
fn tracked(ms: f64, key: f64) -> f64 {
    ms * (-(key - MIDDLE_C) / DECAY_HALVING_KEYS).exp2()
}

#[derive(Default)]
pub(super) struct Voice {
    key: f64,
    gain: f64,
    pickup: Pickup,
    phase: f64,
    bar_phase: f64,
    bell_phase: f64,
    tine_env: f64,
    bar_env: f64,
    bar_rise: f64,
    bell_env: f64,
    attack: f64,
    hammer_env: f64,
    hammer_state: f64,
    hammer_lowpass: f64,
    damper_env: f64,
    damper_state: f64,
    release_env: f64,
    released: bool,
    /// DC blocker over the pickup, whose offset leaves a DC level.
    dc_in: f64,
    dc_out: f64,
    noise: Noise,
}

impl Voice {
    /// Strikes `key` at `velocity` (0 to 1).
    /// Strikes the tine at `pitch`, in fractional MIDI keys.
    pub(super) fn strike(&mut self, pitch: f64, velocity: f64, seed: u32, shared: &Shared) {
        let velocity = velocity.clamp(0.0, 1.0);
        let curve = velocity.powf(VELOCITY_CURVE);
        *self = Self {
            key: pitch,
            gain: 1.0 - shared.velocity + shared.velocity * curve,
            pickup: Pickup::new(shared.bark, shared.bias, velocity),
            tine_env: 1.0,
            bar_env: 1.0,
            bell_env: velocity,
            hammer_env: shared.hammer * HAMMER_LEVEL * curve,
            hammer_lowpass: lowpass(
                HAMMER_HZ.0 + shared.hammer * (HAMMER_HZ.1 - HAMMER_HZ.0),
                shared.rate,
            ),
            release_env: 1.0,
            noise: Noise::seeded(seed),
            ..Self::default()
        };
    }

    /// Lifts the key: the damper lands with a soft thump.
    pub(super) fn release(&mut self, shared: &Shared) {
        if !self.released {
            self.released = true;
            self.damper_env = shared.release_noise * DAMPER_LEVEL * self.gain;
        }
    }

    /// Whether anything is still sounding.
    pub(super) fn sounding(&self) -> bool {
        let ringing = (self.tine_env + self.bar_env) * self.release_env > SILENT;
        ringing || self.damper_env > SILENT || self.hammer_env > SILENT
    }

    /// Adds `out.len()` frames of this voice to `out`.
    pub(super) fn render(&mut self, shared: &Shared, out: &mut [f64]) {
        let rate = shared.rate;
        let step = hz(self.key + shared.tune + shared.bend) / rate;
        let bar_step = step * ratio(BAR_DETUNE_CENTS / 100.0);
        let bell_step = step * BELL_RATIO;
        let tine_keep = below_limit(step);
        let bell_level = shared.bell * below_limit(bell_step);
        let decay_ms = tracked(shared.decay_ms, self.key);
        let tine_decay = decay(decay_ms, rate);
        let bar_decay = decay(decay_ms * BAR_DECAY_RATIO, rate);
        let bell_decay = decay(tracked(shared.bell_decay_ms, self.key), rate);
        let bar_rise = 1.0 - decay(BAR_RISE_MS, rate);
        let tine = shared.tine;
        for out in out.iter_mut() {
            let picked = self.pickup.read(
                sine(self.phase) * self.tine_env
                    + bell_level * self.bell_env * sine(self.bell_phase),
            );
            let blocked = picked - self.dc_in + shared.dc_coef * self.dc_out;
            self.dc_in = picked;
            self.dc_out = blocked;
            let picked = blocked;
            let bar = sine(self.bar_phase) * self.bar_env * self.bar_rise;
            let body = (tine * picked + (1.0 - tine) * bar) * tine_keep;
            let noise = self.noise.next();
            self.hammer_state += (noise - self.hammer_state) * self.hammer_lowpass;
            self.damper_state += (noise - self.damper_state) * shared.damper_lowpass;
            let hammer = self.hammer_state * self.hammer_env;
            let damper = self.damper_state * self.damper_env;
            self.attack = (self.attack + shared.attack_step).min(1.0);
            *out += (body + hammer) * self.gain * self.attack * self.release_env + damper;

            self.phase = (self.phase + step).fract();
            self.bar_phase = (self.bar_phase + bar_step).fract();
            self.bell_phase = (self.bell_phase + bell_step).fract();
            self.tine_env *= tine_decay;
            self.bar_env *= bar_decay;
            self.bell_env *= bell_decay;
            self.bar_rise += (1.0 - self.bar_rise) * bar_rise;
            self.hammer_env *= shared.hammer_decay;
            self.damper_env *= shared.damper_decay;
            if self.released {
                self.release_env *= shared.release;
            }
        }
        for value in [
            &mut self.hammer_state,
            &mut self.damper_state,
            &mut self.hammer_env,
            &mut self.damper_env,
            &mut self.bell_env,
            &mut self.dc_out,
        ] {
            if value.abs() < FLUSH {
                *value = 0.0;
            }
        }
    }
}
