//! Prism's envelopes: attack, hold, decay, sustain and release, each
//! segment with its own curve. With no hold and straight curves the
//! arithmetic is the shared instrument envelope's, step for step, so old
//! patches render bit for bit as before.

use super::config::CURVE_BEND;

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// Rates of one envelope at the current sample rate.
#[derive(Clone, Copy, Default)]
pub(super) struct Shape {
    attack_step: f64,
    decay_step: f64,
    sustain: f64,
    release_rate: f64,
    hold_frames: u32,
    /// Bend of the attack, decay and release; 0.0 is a straight segment.
    bends: [f64; 3],
}

/// The bend factor of a curve from -1.0 to 1.0. Positive curves sag toward
/// the start value, negative ones bulge toward the end value.
pub(super) fn bend_factor(curve: f64) -> f64 {
    (curve.clamp(-1.0, 1.0) * CURVE_BEND).exp2() - 1.0
}

/// `x` from 0.0 to 1.0 bent by a factor from `bend_factor`.
#[inline]
pub(super) fn bend(x: f64, factor: f64) -> f64 {
    x / (1.0 + factor * (1.0 - x))
}

impl Shape {
    /// Times in milliseconds, sustain from 0.0 to 1.0, curves from -1.0 to 1.0.
    pub(super) fn new(
        [attack, decay, sustain, release]: [f64; 4],
        hold_ms: f64,
        curves: [f64; 3],
        rate: f64,
    ) -> Self {
        let step = |ms: f64| 1.0 / (ms * 0.001 * rate).max(1.0);
        Self {
            attack_step: step(attack),
            decay_step: step(decay),
            sustain,
            release_rate: step(release),
            hold_frames: (hold_ms.max(0.0) * 0.001 * rate) as u32,
            bends: curves.map(|curve| {
                if curve == 0.0 {
                    0.0
                } else {
                    bend_factor(curve)
                }
            }),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Envelope {
    stage: Stage,
    /// The straight-line level; the output bends it.
    level: f64,
    release_level: f64,
    hold_left: u32,
    /// The last output.
    out: f64,
}

impl Envelope {
    pub(super) fn active(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub(super) fn released(&self) -> bool {
        self.stage == Stage::Release
    }

    /// The last output.
    pub(super) fn output(&self) -> f64 {
        self.out
    }

    pub(super) fn trigger(&mut self) {
        self.stage = Stage::Attack;
    }

    pub(super) fn release(&mut self) {
        if self.active() && !self.released() {
            self.stage = Stage::Release;
            // Release from what is heard, so a bent segment does not jump.
            self.level = self.out;
            self.release_level = self.out;
        }
    }

    pub(super) fn next(&mut self, shape: &Shape) -> f64 {
        self.out = match self.stage {
            Stage::Idle => self.level,
            Stage::Attack => {
                self.level = (self.level + shape.attack_step).min(1.0);
                if self.level >= 1.0 {
                    self.hold_left = shape.hold_frames;
                    self.stage = if shape.hold_frames > 0 {
                        Stage::Hold
                    } else {
                        Stage::Decay
                    };
                }
                curved(self.level, shape.bends[0])
            }
            Stage::Hold => {
                self.hold_left = self.hold_left.saturating_sub(1);
                if self.hold_left == 0 {
                    self.stage = Stage::Decay;
                }
                self.level
            }
            Stage::Decay => {
                self.level =
                    (self.level - shape.decay_step * (1.0 - shape.sustain)).max(shape.sustain);
                if self.level <= shape.sustain {
                    self.stage = Stage::Sustain;
                }
                let span = 1.0 - shape.sustain;
                if shape.bends[1] == 0.0 || span <= 0.0 {
                    self.level
                } else {
                    let left = (self.level - shape.sustain) / span;
                    shape.sustain + span * bend(left, shape.bends[1])
                }
            }
            Stage::Sustain => {
                self.level = shape.sustain;
                self.level
            }
            Stage::Release => {
                self.level -= self.release_level * shape.release_rate;
                if self.level <= 1e-10 {
                    *self = Self::default();
                    return self.level;
                }
                if shape.bends[2] == 0.0 || self.release_level <= 0.0 {
                    self.level
                } else {
                    self.release_level * bend(self.level / self.release_level, shape.bends[2])
                }
            }
        };
        self.out
    }
}

#[inline]
fn curved(level: f64, factor: f64) -> f64 {
    if factor == 0.0 {
        level
    } else {
        bend(level, factor)
    }
}
