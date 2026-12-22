//! One synth voice: oscillator, envelope and filter.

use std::f64::consts::{PI, TAU};

use crate::builtin::instrument::{VoiceExpression, blep, ratio};
use crate::{NoteEvent, NoteGlide};

use super::config::{A4_HZ, A4_KEY, SEMITONES_PER_OCTAVE};

/// Oscillator shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Wave {
    #[default]
    Saw,
    Square,
    Sine,
}

/// Waves in parameter value order, matching `WAVE_LABELS`.
pub(super) const WAVES: [Wave; 3] = [Wave::Saw, Wave::Square, Wave::Sine];

/// Envelope segment lengths in frames, and the sustain level.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct EnvelopeTimes {
    pub(super) attack: f64,
    pub(super) decay: f64,
    pub(super) sustain: f64,
    pub(super) release: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Linear ADSR.
#[derive(Debug, Clone, Copy, Default)]
struct Envelope {
    stage: Stage,
    level: f64,
    release_step: f64,
}

impl Envelope {
    fn next(&mut self, times: &EnvelopeTimes) -> f64 {
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level += 1.0 / times.attack;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= (1.0 - times.sustain) / times.decay;
                if self.level <= times.sustain {
                    self.level = times.sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = times.sustain,
            Stage::Release => {
                self.level -= self.release_step;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// Coefficients of a state-variable low-pass filter (topology-preserving form).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct FilterCoefficients {
    a1: f64,
    a2: f64,
    a3: f64,
}

impl FilterCoefficients {
    /// For a cutoff in hertz and a damping from 2.0 (none) toward 0 (self-oscillation).
    pub(super) fn new(cutoff: f64, damping: f64, sample_rate: f64) -> Self {
        let g = (PI * cutoff / sample_rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + damping));
        let a2 = g * a1;
        Self { a1, a2, a3: g * a2 }
    }
}

/// A playing note.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Voice {
    pub(super) note: Option<NoteEvent>,
    pub(super) expression: VoiceExpression,
    /// Lower is older, for stealing.
    pub(super) age: u64,
    velocity: f64,
    phase: f64,
    step: f64,
    /// Pitch factor of a portamento or slide, 1.0 once it has arrived.
    glide: f64,
    /// Factor `glide` is multiplied by each frame.
    glide_rate: f64,
    glide_left: u32,
    envelope: Envelope,
    /// Filter memory.
    low: f64,
    band: f64,
}

impl Voice {
    pub(super) fn is_idle(&self) -> bool {
        self.envelope.stage == Stage::Idle
    }

    pub(super) fn is_released(&self) -> bool {
        matches!(self.envelope.stage, Stage::Release | Stage::Idle)
    }

    /// Starts a note. A stolen voice keeps its level, so the attack does not
    /// click. A portamento note starts at its `from` key and glides.
    pub(super) fn start(&mut self, note: NoteEvent, age: u64, sample_rate: f64) {
        self.note = Some(note);
        self.expression = VoiceExpression::default();
        self.age = age;
        self.velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        self.step = step_for(note.pitch(), sample_rate);
        self.glide_left = 0;
        self.glide = 1.0;
        if let NoteGlide::Portamento { from, frames } = note.glide {
            self.glide_from(step_for(f64::from(from), sample_rate), frames);
        }
        if self.is_idle() {
            self.phase = 0.0;
            self.low = 0.0;
            self.band = 0.0;
        }
        self.envelope.stage = Stage::Attack;
    }

    /// Bends this voice to `key` over `frames` without restarting it; its
    /// note, and so its note off, stays.
    pub(super) fn slide(&mut self, pitch: f64, frames: u32, sample_rate: f64) {
        let current = self.step * self.glide;
        self.step = step_for(pitch, sample_rate);
        self.glide_left = 0;
        self.glide = 1.0;
        self.glide_from(current, frames);
    }

    /// Starts a glide from `step` to the voice's own step over `frames`,
    /// even in log frequency.
    fn glide_from(&mut self, step: f64, frames: u32) {
        if frames == 0 || step <= 0.0 || self.step <= 0.0 {
            return;
        }
        self.glide = step / self.step;
        self.glide_rate = self.glide.recip().powf(1.0 / f64::from(frames));
        self.glide_left = frames;
    }

    /// The glide factor for this frame, then one frame on.
    fn next_glide(&mut self) -> f64 {
        let factor = self.glide;
        if self.glide_left > 0 {
            self.glide_left -= 1;
            self.glide = if self.glide_left == 0 {
                1.0
            } else {
                self.glide * self.glide_rate
            };
        }
        factor
    }

    pub(super) fn release(&mut self, times: &EnvelopeTimes) {
        if !self.is_released() {
            self.envelope.stage = Stage::Release;
            self.envelope.release_step = self.envelope.level.max(f64::EPSILON) / times.release;
        }
    }

    pub(super) fn silence(&mut self) {
        *self = Self::default();
    }

    fn oscillator(&self, wave: Wave, step: f64) -> f64 {
        let phase = self.phase;
        match wave {
            Wave::Saw => 2.0 * phase - 1.0 - blep(phase, step),
            Wave::Square => {
                let raw = if phase < 0.5 { 1.0 } else { -1.0 };
                raw + blep(phase, step) - blep((phase + 0.5).fract(), step)
            }
            Wave::Sine => (TAU * phase).sin(),
        }
    }

    /// Adds this voice into `out`, its pitch scaled by `bend`.
    pub(super) fn render(
        &mut self,
        out: &mut [f32],
        wave: Wave,
        times: &EnvelopeTimes,
        filter: &FilterCoefficients,
        bend: f64,
    ) {
        let bend = bend * ratio(self.expression.bend());
        for sample in out.iter_mut() {
            if self.is_idle() {
                return;
            }
            let step = self.step * bend * self.next_glide();
            let level = self.envelope.next(times) * self.velocity * self.expression.next_gain();
            let input = self.oscillator(wave, step);
            self.phase = (self.phase + step).fract();
            let drive = input - self.low;
            let band = filter.a1 * self.band + filter.a2 * drive;
            let low = self.low + filter.a2 * self.band + filter.a3 * drive;
            self.band = 2.0 * band - self.band;
            self.low = 2.0 * low - self.low;
            *sample += (low * level) as f32;
        }
    }
}

/// Phase step per frame of `key`.
fn step_for(pitch: f64, sample_rate: f64) -> f64 {
    A4_HZ * 2.0_f64.powf((pitch - A4_KEY) / SEMITONES_PER_OCTAVE) / sample_rate
}
