//! Thump: a monophonic 808 and sub voice. A sine-to-triangle oscillator
//! starts above the note and drops onto it, under a soft attack (Body),
//! hold, decay and release. Overlapping notes glide without retriggering
//! (or every note glides, in Always mode), last note wins. Drive saturates
//! before a two-pole low-pass Tone, and a built-in kick layer can land up to
//! 30 ms after the note for a late thump.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;

pub use config::THUMP_ID;
pub(super) use layout::layout;

use std::f64::consts::{PI, TAU};

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::kick::{KickTone, KickVoice};
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, NoteGlide, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use params::*;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(THUMP_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Thump::new()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Hold,
    Decay,
    Release,
}

/// Coefficients that follow the parameters, worked out once per segment.
#[derive(Clone, Copy)]
struct Tone {
    drop: f64,
    decay: f64,
    release: f64,
    drive: f64,
    drive_norm: f64,
    tone: f64,
    kick: KickTone,
}

struct Thump {
    rate: f64,
    params: [f64; PARAM_COUNT],
    /// Held keys, oldest first, each with the pitch it plays at (its key
    /// plus its fine pitch).
    held: [(u8, f64); HELD_KEYS],
    held_len: usize,
    /// Pitch bend in semitones.
    bend: f64,
    // Pitch, in semitones before Tune and bend.
    pitch: f64,
    glide_from: f64,
    glide_to: f64,
    glide_pos: f64,
    glide_len: f64,
    drop_env: f64,
    phase: f64,
    // Amp envelope.
    stage: Stage,
    level: f64,
    attack_from: f64,
    attack_pos: f64,
    attack_len: f64,
    hold_left: f64,
    velocity: f64,
    filter: [f64; 2],
    // Kick layer.
    kick: KickVoice,
    kick_wait: Option<usize>,
    kick_key: u8,
    kick_velocity: f32,
    kick_fine_pitch: f32,
}

impl Thump {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            held: [(0, 0.0); HELD_KEYS],
            held_len: 0,
            bend: 0.0,
            pitch: 0.0,
            glide_from: 0.0,
            glide_to: 0.0,
            glide_pos: 0.0,
            glide_len: 0.0,
            drop_env: 0.0,
            phase: 0.0,
            stage: Stage::Idle,
            level: 0.0,
            attack_from: 0.0,
            attack_pos: 0.0,
            attack_len: 1.0,
            hold_left: 0.0,
            velocity: 0.0,
            filter: [0.0; 2],
            kick: KickVoice::default(),
            kick_wait: None,
            kick_key: 0,
            kick_velocity: 0.0,
            kick_fine_pitch: 0.0,
        }
    }

    fn frames(&self, ms: f64) -> f64 {
        ms * 0.001 * self.rate
    }

    fn last_key(&self) -> Option<(u8, f64)> {
        self.held_len.checked_sub(1).map(|last| self.held[last])
    }

    fn press(&mut self, key: u8, pitch: f64) {
        self.remove(key);
        if self.held_len == HELD_KEYS {
            self.held.copy_within(1.., 0);
            self.held_len -= 1;
        }
        self.held[self.held_len] = (key, pitch);
        self.held_len += 1;
    }

    fn remove(&mut self, key: u8) {
        if let Some(at) = self.held[..self.held_len]
            .iter()
            .position(|&(held, _)| held == key)
        {
            self.held.copy_within(at + 1..self.held_len, at);
            self.held_len -= 1;
        }
    }

    /// Moves the pitch to `key` over the glide time, starting now.
    fn glide(&mut self, key: f64) {
        self.glide_over(key, self.frames(self.params[GLIDE]));
    }

    /// Moves the pitch to `key` over `frames`, starting now.
    fn glide_over(&mut self, key: f64, frames: f64) {
        self.glide_from = self.pitch;
        self.glide_to = key;
        self.glide_pos = 0.0;
        self.glide_len = frames;
        if self.glide_len < 1.0 {
            self.pitch = key;
            self.glide_len = 0.0;
        }
    }

    fn jump(&mut self, key: f64) {
        self.pitch = key;
        self.glide_to = key;
        self.glide_len = 0.0;
    }

    fn note_on(&mut self, note: NoteEvent) {
        let sounding = self.stage != Stage::Idle;
        let key = note.pitch();
        // A slide bends the sounding note and leaves its note off alone.
        if let NoteGlide::Slide { frames } = note.glide
            && sounding
        {
            self.glide_over(key, f64::from(frames));
            return;
        }
        let legato = self.held_len > 0 && sounding;
        self.press(note.key, key);
        if let NoteGlide::Portamento { from, frames } = note.glide {
            if !sounding {
                self.pitch = f64::from(from);
            }
            self.glide_over(key, f64::from(frames));
            if legato {
                return;
            }
        } else if legato {
            self.glide(key);
            return;
        } else if self.params[GLIDE_MODE] >= GLIDE_ALWAYS - 0.5 && sounding {
            self.glide(key);
        } else {
            self.jump(key);
        }
        if self.level < PHASE_RESET_LEVEL {
            self.phase = 0.0;
        }
        let attack_ms = MIN_ATTACK_MS + self.params[BODY] * (MAX_ATTACK_MS - MIN_ATTACK_MS);
        self.stage = Stage::Attack;
        self.attack_from = self.level;
        self.attack_pos = 0.0;
        self.attack_len = self.frames(attack_ms).max(1.0);
        self.velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        self.drop_env = 1.0;
        if self.params[KICK_LEVEL] > 0.0 {
            let key = i32::from(note.key) + self.params[KICK_PITCH] as i32;
            self.kick_key = key.clamp(0, 127) as u8;
            self.kick_velocity = note.velocity;
            self.kick_fine_pitch = note.fine_pitch;
            self.kick_wait = Some(self.frames(self.params[KICK_OFFSET]).round() as usize);
        }
    }

    fn note_off(&mut self, note: NoteEvent) {
        let was = self.last_key().map(|(key, _)| key);
        self.remove(note.key);
        match self.last_key() {
            None => self.release(),
            Some((_, pitch)) if was == Some(note.key) => self.glide(pitch),
            Some(_) => {}
        }
    }

    fn release(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    fn tone(&self) -> Tone {
        let gain = 10f64.powf(self.params[DRIVE] / 20.0);
        let cutoff = self.params[TONE].min(MAX_TONE * self.rate);
        Tone {
            drop: decay(self.params[DROP_TIME], self.rate),
            decay: decay(self.params[DECAY], self.rate),
            release: decay(self.params[RELEASE], self.rate),
            drive: gain,
            drive_norm: 1.0 / gain.tanh(),
            tone: 1.0 - (-TAU * cutoff / self.rate).exp(),
            kick: KickTone::new(
                [
                    KICK_SWEEP,
                    KICK_SWEEP_MS,
                    KICK_DECAY_MS,
                    self.params[KICK_PUNCH],
                    KICK_DISTORTION,
                    self.params[KICK_LEVEL],
                ],
                self.rate,
            ),
        }
    }

    /// Advances the amp envelope one frame.
    fn envelope(&mut self, tone: &Tone) {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.attack_pos += 1.0;
                let at = self.attack_pos / self.attack_len;
                if at >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Hold;
                    self.hold_left = self.frames(self.params[HOLD]);
                } else {
                    let soft = 0.5 - 0.5 * (PI * at).cos();
                    self.level = self.attack_from + (1.0 - self.attack_from) * soft;
                }
            }
            Stage::Hold => {
                self.hold_left -= 1.0;
                if self.hold_left <= 0.0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level *= tone.decay,
            Stage::Release => self.level *= tone.release,
        }
        if matches!(self.stage, Stage::Decay | Stage::Release) && self.level < SILENT {
            self.stage = Stage::Idle;
            self.level = 0.0;
        }
    }

    /// One frame of the 808 voice, before the kick layer.
    fn body(&mut self, tone: &Tone) -> f64 {
        if self.glide_pos < self.glide_len {
            self.glide_pos += 1.0;
            let at = self.glide_pos / self.glide_len;
            self.pitch = self.glide_from + (self.glide_to - self.glide_from) * at;
        }
        self.envelope(tone);
        if self.stage == Stage::Idle {
            self.filter = [0.0; 2];
            return 0.0;
        }
        let semitones =
            self.pitch + self.params[TUNE] + self.params[DROP] * self.drop_env + self.bend;
        self.drop_env *= tone.drop;
        if self.drop_env < FLUSH {
            self.drop_env = 0.0;
        }
        let step = (hz(semitones) / self.rate).min(0.45);
        let shape = self.params[SHAPE];
        let triangle = 1.0 - 4.0 * ((self.phase + 0.25).fract() - 0.5).abs();
        let raw = sine(self.phase) * (1.0 - shape) + triangle * shape;
        self.phase = (self.phase + step).fract();
        let mut signal = (raw * tone.drive).tanh() * tone.drive_norm;
        for state in &mut self.filter {
            *state += (signal - *state) * tone.tone;
            if state.abs() < FLUSH {
                *state = 0.0;
            }
            signal = *state;
        }
        signal * self.level * self.velocity
    }

    fn kick(&mut self, tone: &Tone) -> f64 {
        match self.kick_wait {
            Some(0) => {
                self.kick.start(
                    self.kick_key,
                    self.kick_velocity,
                    self.kick_fine_pitch,
                    self.rate,
                );
                self.kick_wait = None;
            }
            Some(wait) => self.kick_wait = Some(wait - 1),
            None => {}
        }
        self.kick.next(tone.kick)
    }
}

impl Segmented for Thump {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => {
                self.held_len = 0;
                self.kick_wait = None;
                self.release();
            }
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let tone = self.tone();
        let level = self.params[LEVEL];
        for (left, right) in left.iter_mut().zip(right) {
            let sample = self.body(&tone) + self.kick(&tone);
            *left = output(sample * level);
            *right = *left;
        }
    }
}

impl Processor for Thump {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        let params = self.params;
        let rate = self.rate;
        *self = Self::new();
        self.params = params;
        self.rate = rate;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
