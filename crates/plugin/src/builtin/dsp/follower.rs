//! A peak envelope follower and a soft saturator.

use super::util::time_coef;

/// Follows the level of a signal with separate attack and release.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct Follower {
    attack: f32,
    release: f32,
    level: f32,
}

impl Follower {
    pub(in crate::builtin) fn set(&mut self, attack_ms: f64, release_ms: f64, rate: f64) {
        self.attack = time_coef(attack_ms, rate);
        self.release = time_coef(release_ms, rate);
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.level = 0.0;
    }

    /// Moves towards `input` (a level, not a signed sample) and returns the
    /// new level.
    #[inline]
    pub(in crate::builtin) fn follow(&mut self, input: f32) -> f32 {
        let coef = if input > self.level {
            self.attack
        } else {
            self.release
        };
        self.level = input + (self.level - input) * coef;
        self.level
    }

    pub(in crate::builtin) fn level(&self) -> f32 {
        self.level
    }
}

/// Tanh drive at `gain` (linear), blended in by `amount` 0 to 1 so small
/// drive settings fade in from clean. Level stays near unity for quiet input.
#[inline]
pub(in crate::builtin) fn saturate(sample: f32, gain: f32, amount: f32) -> f32 {
    if amount <= 0.0 {
        return sample;
    }
    let shaped = (sample * gain).tanh() / gain.max(1.0e-6);
    sample + (shaped - sample) * amount.min(1.0)
}
