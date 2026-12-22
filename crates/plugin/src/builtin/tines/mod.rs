//! Tines: an electric piano. Each key strikes a tine that rings with its
//! tonebar; an electromagnetic pickup reads the tine off-centre, so harder
//! strikes bark. A bell partial, a hammer click and a damper thump on
//! release sit on top. The voices run through a preamp drive, a tone
//! low-pass, tremolo or autopan and an optional chorus.

mod config;
mod fx;
mod layout;
mod params;
#[cfg(test)]
mod tests;
mod voice;

pub use config::TINES_ID;
pub(super) use layout::layout;

use std::marker::PhantomData;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use fx::{Amp, AmpState};
use params::*;
use voice::{Shared, Voice};

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(TINES_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Tines::<Fast>::new()),
    }
}

#[derive(Default)]
struct Slot {
    note: Option<NoteEvent>,
    voice: Voice,
    age: u64,
}

/// The piano, with its sines and curves from `M`.
struct Tines<M> {
    rate: f64,
    params: [f64; PARAM_COUNT],
    slots: [Slot; POLYPHONY],
    age: u64,
    /// Pitch bend in semitones.
    bend: f64,
    amp: AmpState,
    /// Mono voice sum of the current segment.
    mix: [f64; MIX_FRAMES],
    maths: PhantomData<M>,
}

impl<M: Maths> Tines<M> {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            slots: std::array::from_fn(|_| Slot::default()),
            age: 0,
            bend: 0.0,
            amp: AmpState::default(),
            mix: [0.0; MIX_FRAMES],
            maths: PhantomData,
        }
    }

    fn shared(&self) -> Shared {
        Shared::new(&self.params, self.rate, self.bend)
    }

    fn note_on(&mut self, note: NoteEvent) {
        let shared = self.shared();
        // A key struck again damps the tine that was still ringing.
        self.note_off(note);
        let index = self
            .slots
            .iter()
            .enumerate()
            .min_by_key(|(_, slot)| (slot.voice.sounding(), slot.note.is_some(), slot.age))
            .map_or(0, |(index, _)| index);
        self.age = self.age.saturating_add(1);
        let slot = &mut self.slots[index];
        slot.note = Some(note);
        slot.age = self.age;
        let seed = (self.age as u32).wrapping_mul(0x9e37_79b9) ^ u32::from(note.key);
        slot.voice
            .strike(note.pitch(), f64::from(note.velocity), seed, &shared);
    }

    fn note_off(&mut self, note: NoteEvent) {
        let shared = self.shared();
        for slot in &mut self.slots {
            if slot.note.is_some_and(|start| matches_note(start, note)) {
                slot.note = None;
                slot.voice.release(&shared);
            }
        }
    }

    fn all_notes_off(&mut self) {
        let shared = self.shared();
        for slot in &mut self.slots {
            slot.note = None;
            slot.voice.release(&shared);
        }
    }
}

impl<M: Maths> Segmented for Tines<M> {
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
        let amp = Amp::new(&self.params, self.rate);
        let level = self.params[LEVEL];
        for (left, right) in left
            .chunks_mut(MIX_FRAMES)
            .zip(right.chunks_mut(MIX_FRAMES))
        {
            let mix = &mut self.mix[..left.len()];
            mix.fill(0.0);
            for slot in &mut self.slots {
                if slot.voice.sounding() {
                    slot.voice.render::<M>(&shared, mix);
                }
            }
            for ((left, right), &sample) in left.iter_mut().zip(right.iter_mut()).zip(mix.iter()) {
                let [l, r] = self.amp.next::<M>(&amp, sample);
                *left = output(l * level);
                *right = output(r * level);
            }
        }
    }
}

impl<M: Maths> Processor for Tines<M> {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.amp.prepare(self.rate);
    }

    fn reset(&mut self) {
        self.slots = std::array::from_fn(|_| Slot::default());
        self.bend = 0.0;
        self.amp.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
