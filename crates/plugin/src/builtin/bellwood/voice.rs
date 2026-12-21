//! One struck body: a bank of modal resonators excited by a mallet's
//! contact pulse, with an optional tube under the bar.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::config::*;
use super::params::*;
use crate::builtin::instrument::{Noise, decay, hz, ratio};

/// Settings every voice reads, worked out once per segment.
#[derive(Clone, Copy)]
pub(super) struct Shared {
    pub rate: f64,
    pub model: usize,
    /// Semitones added to every key: Tune, Fine and the pitch bend.
    pub offset: f64,
    pub hardness: f64,
    pub mallet_noise: f64,
    pub position: f64,
    pub decay_ms: f64,
    pub damping: f64,
    pub stretch: f64,
    pub resonator: f64,
    pub velocity: f64,
    pub velocity_hardness: f64,
    pub release: f64,
    pub spread: f64,
    pub tube_rise: f64,
}

impl Shared {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64, bend: f64) -> Self {
        Self {
            rate,
            model: model_index(params[MODEL]),
            offset: params[TUNE] + params[FINE] + bend,
            hardness: params[HARDNESS],
            mallet_noise: params[MALLET_NOISE],
            position: params[POSITION],
            decay_ms: params[DECAY],
            damping: params[DAMPING],
            stretch: params[STRETCH],
            resonator: params[RESONATOR],
            velocity: params[VELOCITY],
            velocity_hardness: params[VELOCITY_HARDNESS],
            release: decay(params[RELEASE], rate),
            spread: params[SPREAD],
            tube_rise: 1.0 - decay(TUBE_RISE_MS, rate),
        }
    }
}

/// The Model choice as an index into `MODELS`.
pub(super) fn model_index(value: f64) -> usize {
    (value.round().max(0.0) as usize).min(MODELS.len() - 1)
}

/// Mode `index`'s frequency ratio after Stretch: modes above the
/// fundamental spread out (or squeeze in) as a power of their ratio.
pub(super) fn stretched(model: &Model, index: usize, stretch: f64) -> f64 {
    model.ratios[index].powf(1.0 + stretch * STRETCH_DEPTH)
}

/// How strongly a strike at `position` (0 at the centre, 1 near the end)
/// drives mode `index`.
pub(super) fn position_weight(index: usize, position: f64) -> f64 {
    let point = 0.5 - POSITION_SPAN * position.clamp(0.0, 1.0);
    (PI * (index + 1) as f64 * point).sin().abs()
}

/// Mallet hardness after velocity: harder strikes harden the mallet.
pub(super) fn struck_hardness(hardness: f64, velocity_hardness: f64, velocity: f64) -> f64 {
    (hardness + velocity_hardness * (velocity - 0.5)).clamp(0.0, 1.0)
}

/// Contact time in seconds at `hardness`, from soft yarn to hard plastic.
pub(super) fn contact_seconds(hardness: f64) -> f64 {
    let (soft, hard) = CONTACT_MS;
    soft * (hard / soft).powf(hardness.clamp(0.0, 1.0)) * 0.001
}

/// Magnitude of a unit-area half-sine contact pulse of `contact` seconds
/// at `frequency`: 1 well below 1 / contact, falling fast above it.
pub(super) fn contact_response(frequency: f64, contact: f64) -> f64 {
    let x = 2.0 * frequency * contact;
    let gap = 1.0 - x * x;
    if gap.abs() < 1e-6 {
        return FRAC_PI_2 * 0.5;
    }
    ((PI * x * 0.5).cos() / gap).abs()
}

/// Ring time of mode `index` in milliseconds at `key`.
pub(super) fn mode_decay_ms(
    model: &Model,
    index: usize,
    shared_decay: f64,
    damping: f64,
    key: f64,
    stretch: f64,
) -> f64 {
    let tracked =
        shared_decay * model.decay_scale * (-(key - MIDDLE_C) / DECAY_HALVING_KEYS).exp2();
    let above = (stretched(model, index, stretch) - 1.0).max(0.0);
    tracked * model.decays[index] / (1.0 + damping * DAMPING_DEPTH * above)
}

/// How much of a mode at `step` cycles per frame stays, fading out below
/// the limit so nothing folds back.
fn below_limit(step: f64) -> f64 {
    ((MODE_LIMIT - step) / MODE_FADE).clamp(0.0, 1.0)
}

/// One-pole low-pass coefficient for `cutoff`.
pub(super) fn lowpass(cutoff: f64, rate: f64) -> f64 {
    1.0 - (-TAU * cutoff.min(MAX_TONE * rate) / rate).exp()
}

/// A decaying phasor: a complex state rotated and shrunk each frame, so a
/// pitch change keeps its amplitude.
#[derive(Clone, Copy, Default)]
struct Phasor {
    re: f64,
    im: f64,
}

impl Phasor {
    #[inline]
    fn next(&mut self, cos: f64, sin: f64, input: f64) -> f64 {
        let re = cos * self.re - sin * self.im + input;
        self.im = sin * self.re + cos * self.im;
        self.re = re;
        self.im
    }

    fn magnitude(&self) -> f64 {
        self.re.abs() + self.im.abs()
    }

    fn flush(&mut self) {
        if self.magnitude() < FLUSH {
            *self = Self::default();
        }
    }
}

#[derive(Default)]
pub(super) struct Voice {
    key: f64,
    modes: [Phasor; MODES],
    /// Each mode's share of the contact pulse.
    drive: [f64; MODES],
    tube: Phasor,
    tube_drive: f64,
    tube_fill: f64,
    /// Frames of mallet contact left, and the contact's length in frames.
    contact_left: u32,
    contact_frames: u32,
    noise_level: f64,
    noise_lowpass: f64,
    noise_state: f64,
    noise: Noise,
    released: bool,
    level: f64,
}

impl Voice {
    /// Strikes `key` at `velocity` (0 to 1). A body still ringing keeps
    /// ringing: the new strike adds to it.
    pub(super) fn strike(&mut self, key: u8, velocity: f64, seed: u32, shared: &Shared) {
        let velocity = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let gain = 1.0 - shared.velocity + shared.velocity * velocity.powf(VELOCITY_CURVE);
        let hardness = struck_hardness(shared.hardness, shared.velocity_hardness, velocity);
        let contact = contact_seconds(hardness);
        let frames = (contact * shared.rate).round().max(1.0);
        let model = &MODELS[shared.model];
        let fundamental = hz(f64::from(key) + shared.offset);
        if (self.key - f64::from(key)).abs() > 0.5 || !self.sounding() {
            *self = Self::default();
        }
        self.key = f64::from(key);
        // Each frame of the half-sine pulse is scaled so its area is 1.
        let pulse = PI / (2.0 * frames);
        for index in 0..MODES {
            let frequency = fundamental * stretched(model, index, shared.stretch);
            self.drive[index] = pulse
                * gain
                * model.gains[index]
                * position_weight(index, shared.position)
                * contact_response(frequency, contact);
        }
        self.tube_drive = pulse * gain * contact_response(fundamental, contact) * TUBE_LEVEL;
        self.contact_frames = frames as u32;
        self.contact_left = frames as u32;
        self.noise_level = shared.mallet_noise * NOISE_LEVEL * gain;
        self.noise_lowpass = lowpass(
            NOISE_HZ.0 + hardness * (NOISE_HZ.1 - NOISE_HZ.0),
            shared.rate,
        );
        self.noise = Noise::seeded(seed);
        self.released = false;
        self.level = 1.0;
    }

    /// Lets the body go: it is damped at the Release time.
    pub(super) fn release(&mut self) {
        self.released = true;
    }

    pub(super) fn key(&self) -> f64 {
        self.key
    }

    /// Whether anything is still sounding.
    pub(super) fn sounding(&self) -> bool {
        self.contact_left > 0 || self.level > SILENT
    }

    /// Adds `left.len()` frames of this voice to `left` and `right`.
    pub(super) fn render(&mut self, shared: &Shared, left: &mut [f64], right: &mut [f64]) {
        let rate = shared.rate;
        let model = &MODELS[shared.model];
        let fundamental = hz(self.key + shared.offset);
        let damp = if self.released { shared.release } else { 1.0 };
        let mut cos = [0.0; MODES];
        let mut sin = [0.0; MODES];
        let mut keep = [0.0; MODES];
        for index in 0..MODES {
            let step = fundamental * stretched(model, index, shared.stretch) / rate;
            let ms = mode_decay_ms(
                model,
                index,
                shared.decay_ms,
                shared.damping,
                self.key,
                shared.stretch,
            );
            let radius = decay(ms, rate) * damp;
            let angle = TAU * step.min(0.5);
            cos[index] = radius * angle.cos();
            sin[index] = radius * angle.sin();
            keep[index] = below_limit(step);
        }
        let tube_step = fundamental * ratio(TUBE_DETUNE_CENTS / 100.0) / rate;
        let tube_ms =
            mode_decay_ms(model, 0, shared.decay_ms, 0.0, self.key, 0.0) * TUBE_DECAY_RATIO;
        let tube_radius = decay(tube_ms, rate) * damp;
        let tube_angle = TAU * tube_step.min(0.5);
        let (tube_cos, tube_sin) = (
            tube_radius * tube_angle.cos(),
            tube_radius * tube_angle.sin(),
        );
        let tube_level = shared.resonator * below_limit(tube_step);
        let pan = ((self.key - MIDDLE_C) / PAN_KEYS * shared.spread).clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * PI * 0.25;
        let (gain_left, gain_right) = (
            angle.cos() * std::f64::consts::SQRT_2,
            angle.sin() * std::f64::consts::SQRT_2,
        );
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            let (pulse, noise) = if self.contact_left > 0 {
                let done = self.contact_frames - self.contact_left;
                let shape = (PI * (f64::from(done) + 0.5) / f64::from(self.contact_frames)).sin();
                self.contact_left -= 1;
                (shape, shape * self.noise.next())
            } else {
                (0.0, 0.0)
            };
            let mut sum = 0.0;
            for index in 0..MODES {
                sum += self.modes[index].next(cos[index], sin[index], pulse * self.drive[index])
                    * keep[index];
            }
            self.tube_fill += (1.0 - self.tube_fill) * shared.tube_rise;
            sum += self.tube.next(tube_cos, tube_sin, pulse * self.tube_drive)
                * self.tube_fill
                * tube_level;
            self.noise_state += (noise * self.noise_level - self.noise_state) * self.noise_lowpass;
            let sample = (sum + self.noise_state) * OUTPUT_GAIN;
            *left += sample * gain_left;
            *right += sample * gain_right;
        }
        if self.noise_state.abs() < FLUSH {
            self.noise_state = 0.0;
        }
        self.tube.flush();
        let mut level = self.tube.magnitude() * tube_level + self.noise_state.abs();
        for (mode, keep) in self.modes.iter_mut().zip(keep) {
            mode.flush();
            level += mode.magnitude() * keep.max(FOLDED_WEIGHT);
        }
        self.level = if level.is_finite() {
            level * OUTPUT_GAIN
        } else {
            0.0
        };
        if !self.level.is_finite() || self.level <= SILENT && self.contact_left == 0 {
            self.modes = [Phasor::default(); MODES];
            self.tube = Phasor::default();
            self.level = 0.0;
        }
    }
}
