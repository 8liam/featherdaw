//! Bellwood: modal mallet percussion. Each key strikes a body (a wood or
//! metal bar, a free bar, a bell, a tine or a glass) that rings as eight
//! modal resonators. The mallet is a half-sine contact pulse: a harder
//! mallet touches for less time and so reaches higher modes. A tube under
//! the bar swells the fundamental, Sustain lets the bodies ring past the
//! note off, and a motor and a tone low-pass follow the voice sum.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;
mod voice;

pub use config::BELLWOOD_ID;
pub(super) use layout::layout;

use std::f64::consts::TAU;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use params::*;
use voice::{Shared, Voice, lowpass};

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(BELLWOOD_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Bellwood::new()),
    }
}

#[derive(Default)]
struct Slot {
    /// The note holding this voice, while its key is down.
    note: Option<NoteEvent>,
    /// The key is up but Sustain holds the body ringing.
    sustained: bool,
    voice: Voice,
    age: u64,
}

struct Bellwood {
    rate: f64,
    params: [f64; PARAM_COUNT],
    slots: [Slot; POLYPHONY],
    age: u64,
    /// Pitch bend in semitones.
    bend: f64,
    tone: [f64; CHANNELS],
    motor_phase: f64,
    mix: [[f64; MIX_FRAMES]; CHANNELS],
}

impl Bellwood {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            slots: std::array::from_fn(|_| Slot::default()),
            age: 0,
            bend: 0.0,
            tone: [0.0; CHANNELS],
            motor_phase: 0.0,
            mix: [[0.0; MIX_FRAMES]; CHANNELS],
        }
    }

    fn shared(&self) -> Shared {
        Shared::new(&self.params, self.rate, self.bend)
    }

    fn sustain(&self) -> bool {
        self.params[SUSTAIN] >= 0.5
    }

    fn note_on(&mut self, note: NoteEvent) {
        let shared = self.shared();
        let key = f64::from(note.key);
        // A body still ringing on the same key is struck again; otherwise
        // a silent voice, then a released one, then the oldest.
        let index = self
            .slots
            .iter()
            .position(|slot| slot.voice.sounding() && (slot.voice.key() - key).abs() < 0.5)
            .or_else(|| {
                self.slots
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, slot)| (slot.voice.sounding(), slot.note.is_some(), slot.age))
                    .map(|(index, _)| index)
            })
            .unwrap_or(0);
        self.age = self.age.saturating_add(1);
        let slot = &mut self.slots[index];
        slot.note = Some(note);
        slot.sustained = false;
        slot.age = self.age;
        let seed = (self.age as u32).wrapping_mul(0x9e37_79b9) ^ u32::from(note.key);
        slot.voice
            .strike(note.key, f64::from(note.velocity), seed, &shared);
    }

    fn note_off(&mut self, note: NoteEvent) {
        let sustain = self.sustain();
        for slot in &mut self.slots {
            if slot.note.is_some_and(|start| matches_note(start, note)) {
                slot.note = None;
                if sustain {
                    slot.sustained = true;
                } else {
                    slot.voice.release();
                }
            }
        }
    }

    fn all_notes_off(&mut self) {
        for slot in &mut self.slots {
            slot.note = None;
            slot.sustained = false;
            slot.voice.release();
        }
    }

    /// Sustain lifted: every body whose key is up is damped.
    fn release_sustained(&mut self) {
        for slot in &mut self.slots {
            if slot.sustained {
                slot.sustained = false;
                slot.voice.release();
            }
        }
    }
}

impl Segmented for Bellwood {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => self.all_notes_off(),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let shared = self.shared();
        let level = self.params[LEVEL];
        let tone = lowpass(self.params[TONE], self.rate);
        let motor = self.params[MOTOR];
        let motor_step = self.params[MOTOR_RATE] / self.rate;
        let motor_offset = MOTOR_SPREAD * self.params[SPREAD];
        for (left, right) in left
            .chunks_mut(MIX_FRAMES)
            .zip(right.chunks_mut(MIX_FRAMES))
        {
            let frames = left.len();
            let [mix_left, mix_right] = &mut self.mix;
            let (mix_left, mix_right) = (&mut mix_left[..frames], &mut mix_right[..frames]);
            mix_left.fill(0.0);
            mix_right.fill(0.0);
            for slot in &mut self.slots {
                if slot.voice.sounding() {
                    slot.voice.render(&shared, mix_left, mix_right);
                }
            }
            for (frame, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let mut out = [mix_left[frame], mix_right[frame]];
                for (channel, sample) in out.iter_mut().enumerate() {
                    let state = &mut self.tone[channel];
                    *state += (*sample - *state) * tone;
                    if state.abs() < FLUSH {
                        *state = 0.0;
                    }
                    let phase = self.motor_phase + motor_offset * channel as f64;
                    let gain = 1.0 - motor * 0.5 * (1.0 - (phase * TAU).sin());
                    *sample = *state * gain * level;
                }
                self.motor_phase = (self.motor_phase + motor_step).fract();
                *left = output(out[0]);
                *right = output(out[1]);
            }
        }
    }
}

impl Processor for Bellwood {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.reset();
    }

    fn reset(&mut self) {
        self.slots = std::array::from_fn(|_| Slot::default());
        self.bend = 0.0;
        self.tone = [0.0; CHANNELS];
        self.motor_phase = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let held = self.sustain();
        set(&SPECS, &mut self.params, id, value);
        if held && !self.sustain() {
            self.release_sustained();
        }
    }
}
