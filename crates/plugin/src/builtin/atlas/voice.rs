//! One playing region: sample position, amplitude envelope and filter state.

use super::config::{MIN_STAGE_SECONDS, RELEASE_FLOOR, SILENT_LEVEL};
use super::patch::{EnvSpec, LoopMode, Region, SampleData};
use crate::NoteEvent;
use crate::builtin::instrument::{FilterState, VoiceExpression};

/// Distance to the sustain level at which the decay stage ends.
const DECAY_DONE: f64 = 1.0e-4;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Delay,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// Delay, attack, hold, decay, sustain, release. Attack is linear; decay and
/// release fall exponentially.
#[derive(Clone, Copy, Default)]
pub(super) struct Envelope {
    stage: Stage,
    level: f64,
    frames_left: f64,
    hold: f64,
    attack_step: f64,
    decay_coef: f64,
    sustain: f64,
    release_coef: f64,
}

fn frames(seconds: f64, rate: f64) -> f64 {
    (seconds.max(MIN_STAGE_SECONDS) * rate).max(1.0)
}

impl Envelope {
    pub(super) fn start(spec: EnvSpec, rate: f64) -> Self {
        Self {
            stage: Stage::Delay,
            level: 0.0,
            frames_left: spec.delay.max(0.0) * rate,
            hold: spec.hold.max(0.0) * rate,
            attack_step: 1.0 / frames(spec.attack, rate),
            decay_coef: RELEASE_FLOOR.powf(1.0 / frames(spec.decay, rate)),
            sustain: spec.sustain.clamp(0.0, 1.0),
            release_coef: RELEASE_FLOOR.powf(1.0 / frames(spec.release, rate)),
        }
    }

    pub(super) fn active(&self) -> bool {
        self.stage != Stage::Idle
    }

    pub(super) fn released(&self) -> bool {
        self.stage == Stage::Release
    }

    pub(super) fn release(&mut self) {
        if self.active() {
            self.stage = Stage::Release;
        }
    }

    pub(super) fn next(&mut self) -> f64 {
        match self.stage {
            Stage::Idle => {}
            Stage::Delay => {
                self.frames_left -= 1.0;
                if self.frames_left <= 0.0 {
                    self.stage = Stage::Attack;
                }
            }
            Stage::Attack => {
                self.level += self.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.frames_left = self.hold;
                    self.stage = Stage::Hold;
                }
            }
            Stage::Hold => {
                self.frames_left -= 1.0;
                if self.frames_left <= 0.0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level = self.sustain + (self.level - self.sustain) * self.decay_coef;
                if self.level - self.sustain <= DECAY_DONE {
                    self.level = self.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {
                if self.sustain <= SILENT_LEVEL {
                    *self = Self::default();
                }
            }
            Stage::Release => {
                self.level *= self.release_coef;
                if self.level <= SILENT_LEVEL {
                    *self = Self::default();
                }
            }
        }
        self.level
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Voice {
    pub note: Option<NoteEvent>,
    pub layer: usize,
    pub region: usize,
    pub off_by: u32,
    pub one_shot: bool,
    pub loop_mode: LoopMode,
    pub position: f64,
    /// Current and target pitch in keys, gliding from one to the other.
    pub pitch: f64,
    pub target: f64,
    /// Only the bend is followed.
    pub expression: VoiceExpression,
    pub env: Envelope,
    pub filters: [FilterState; 2],
    /// Velocity and region gain, before layer volume and pan.
    pub gain: f64,
    pub age: u64,
}

impl Voice {
    pub(super) fn active(&self) -> bool {
        self.env.active()
    }

    pub(super) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Releases the voice unless it is a one-shot that ignores note-off.
    pub(super) fn note_off(&mut self, force: bool) {
        if !self.one_shot || force {
            self.env.release();
        }
    }

    /// The next interpolated frame, or `None` past the end of the region.
    pub(super) fn read(
        &mut self,
        sample: &SampleData,
        region: &Region,
        step: f64,
    ) -> Option<[f64; 2]> {
        let looping = match self.loop_mode {
            LoopMode::Continuous => true,
            LoopMode::Sustain => !self.env.released(),
            LoopMode::NoLoop | LoopMode::OneShot => false,
        };
        let (start, end) = (region.loop_start as f64, region.loop_end as f64);
        if looping && self.position >= end {
            self.position = start + (self.position - start).rem_euclid(end - start);
            if self.position >= end {
                self.position = start;
            }
        }
        let last = region.end.min(sample.len());
        if self.position < 0.0 || self.position >= last as f64 {
            return None;
        }
        let index = self.position as usize;
        let fraction = self.position.fract();
        let next = if looping && index + 1 >= region.loop_end {
            region.loop_start
        } else if index + 1 < last {
            index + 1
        } else {
            index
        };
        self.position += step;
        let a = sample.frame(index);
        let b = sample.frame(next);
        Some([
            a[0] + (b[0] - a[0]) * fraction,
            a[1] + (b[1] - a[1]) * fraction,
        ])
    }
}
