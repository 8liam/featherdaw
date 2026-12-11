//! An ADSR envelope whose stages bend by a curve amount.

/// Stage lengths as progress per frame, plus sustain and curve.
#[derive(Clone, Copy)]
pub(super) struct EnvShape {
    attack: f64,
    decay: f64,
    sustain: f64,
    release: f64,
    /// Exponent of the stage curve; 1 is linear.
    power: f64,
    /// Whether the curve front-loads movement (punchy) or back-loads it.
    fast: bool,
}

impl EnvShape {
    /// `times` are attack, decay, sustain level and release, in milliseconds
    /// except sustain. `curve` runs from -1 (slow start) to 1 (fast start).
    pub(super) fn new([attack, decay, sustain, release, curve]: [f64; 5], rate: f64) -> Self {
        let step = |ms: f64| 1.0 / (ms * 0.001 * rate).max(1.0);
        Self {
            attack: step(attack),
            decay: step(decay),
            sustain,
            release: step(release),
            power: 1.0 + 3.0 * curve.abs(),
            fast: curve >= 0.0,
        }
    }

    fn bend(&self, progress: f64) -> f64 {
        if self.fast {
            1.0 - (1.0 - progress).powf(self.power)
        } else {
            progress.powf(self.power)
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Envelope state. `level` is 0 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct CurveEnv {
    stage: Stage,
    progress: f64,
    level: f64,
    from: f64,
}

impl CurveEnv {
    pub(super) fn active(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub(super) fn level(&self) -> f64 {
        self.level
    }

    /// Starts the attack from the current level, so a retrigger does not click.
    pub(super) fn trigger(&mut self) {
        self.stage = Stage::Attack;
        self.progress = 0.0;
        self.from = self.level;
    }

    pub(super) fn release(&mut self) {
        if self.active() && self.stage != Stage::Release {
            self.stage = Stage::Release;
            self.progress = 0.0;
            self.from = self.level;
        }
    }

    /// Moves on by `frames` and returns the new level.
    pub(super) fn advance(&mut self, shape: &EnvShape, frames: f64) -> f64 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.progress += shape.attack * frames;
                if self.progress >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                    self.progress = 0.0;
                } else {
                    self.level = self.from + (1.0 - self.from) * shape.bend(self.progress);
                }
            }
            Stage::Decay => {
                self.progress += shape.decay * frames;
                if self.progress >= 1.0 {
                    self.level = shape.sustain;
                    self.stage = Stage::Sustain;
                } else {
                    self.level = 1.0 - (1.0 - shape.sustain) * shape.bend(self.progress);
                }
            }
            Stage::Sustain => self.level = shape.sustain,
            Stage::Release => {
                self.progress += shape.release * frames;
                if self.progress >= 1.0 {
                    *self = Self::default();
                } else {
                    self.level = self.from * (1.0 - shape.bend(self.progress));
                }
            }
        }
        self.level
    }
}
