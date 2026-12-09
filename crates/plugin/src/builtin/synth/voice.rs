//! One synth voice: oscillator, envelope and filter.

use std::f64::consts::{PI, TAU};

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

/// Band-limits the jump of a saw or square wave at phase `t` (polyBLEP).
fn blep(t: f64, step: f64) -> f64 {
    if t < step {
        let t = t / step;
        t + t - t * t - 1.0
    } else if t > 1.0 - step {
        let t = (t - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// A playing note.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Voice {
    pub(super) key: u8,
    /// Lower is older, for stealing.
    pub(super) age: u64,
    velocity: f64,
    phase: f64,
    step: f64,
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

    /// Starts a note. A stolen voice keeps its level, so the attack does not click.
    pub(super) fn start(&mut self, key: u8, velocity: f32, age: u64, sample_rate: f64) {
        let hz = A4_HZ * 2.0_f64.powf((f64::from(key) - A4_KEY) / SEMITONES_PER_OCTAVE);
        self.key = key;
        self.age = age;
        self.velocity = f64::from(velocity.clamp(0.0, 1.0));
        self.step = hz / sample_rate;
        if self.is_idle() {
            self.phase = 0.0;
            self.low = 0.0;
            self.band = 0.0;
        }
        self.envelope.stage = Stage::Attack;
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

    fn oscillator(&self, wave: Wave) -> f64 {
        let phase = self.phase;
        match wave {
            Wave::Saw => 2.0 * phase - 1.0 - blep(phase, self.step),
            Wave::Square => {
                let raw = if phase < 0.5 { 1.0 } else { -1.0 };
                raw + blep(phase, self.step) - blep((phase + 0.5).fract(), self.step)
            }
            Wave::Sine => (TAU * phase).sin(),
        }
    }

    /// Adds this voice into `out`.
    pub(super) fn render(
        &mut self,
        out: &mut [f32],
        wave: Wave,
        times: &EnvelopeTimes,
        filter: &FilterCoefficients,
    ) {
        for sample in out.iter_mut() {
            if self.is_idle() {
                return;
            }
            let level = self.envelope.next(times) * self.velocity;
            let input = self.oscillator(wave);
            self.phase = (self.phase + self.step).fract();
            let drive = input - self.low;
            let band = filter.a1 * self.band + filter.a2 * drive;
            let low = self.low + filter.a2 * self.band + filter.a3 * drive;
            self.band = 2.0 * band - self.band;
            self.low = 2.0 * low - self.low;
            *sample += (low * level) as f32;
        }
    }
}
