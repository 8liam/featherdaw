//! Drawbar: a tonewheel organ. One bank of 91 sine wheels, shared by every
//! key, is tapped through nine drawbars (16' to 1'). Single-trigger
//! percussion on the second or third harmonic, key click and a subtle
//! wheel leakage sit on top. The bank runs through a vibrato and chorus
//! scanner, a preamp with tone control and a rotary speaker whose horn and
//! drum ramp between their slow and fast speeds.

mod config;
mod fx;
mod layout;
mod manual;
mod params;
#[cfg(test)]
mod tests;

pub use config::DRAWBAR_ID;
pub(super) use layout::layout;

use std::marker::PhantomData;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use fx::{Chain, ChainState};
use manual::{Manual, Registration, Rotating, SineTable, Wheels};
use params::*;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(DRAWBAR_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Drawbar::<Rotating>::new()),
    }
}

/// The organ, with its wheels spun by `W`.
struct Drawbar<W> {
    rate: f64,
    params: [f64; PARAM_COUNT],
    /// Pitch bend in semitones.
    bend: f64,
    table: SineTable,
    manual: Manual,
    chain: ChainState,
    /// Mono bank sum of the current chunk.
    mix: [f64; MIX_FRAMES],
    wheels: PhantomData<W>,
}

impl<W: Wheels> Drawbar<W> {
    fn new() -> Self {
        let params = defaults(&SPECS);
        let mut chain = ChainState::default();
        chain.prepare(DEFAULT_RATE);
        chain.reset(&params);
        Self {
            rate: DEFAULT_RATE,
            params,
            bend: 0.0,
            table: SineTable::new(),
            manual: Manual::new(),
            chain,
            mix: [0.0; MIX_FRAMES],
            wheels: PhantomData,
        }
    }

    fn registration(&self) -> Registration {
        Registration::new(&self.params, self.rate)
    }
}

impl<W: Wheels> Segmented for Drawbar<W> {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.manual.note_on(note.key, &self.registration()),
            EventKind::NoteOff(note) => self.manual.note_off(note.key, &self.registration()),
            EventKind::AllNotesOff => self.manual.all_notes_off(),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let registration = self.registration();
        let chain = Chain::new(&self.params, self.rate);
        let level = self.params[LEVEL];
        self.manual.retune(self.params[TUNE] + self.bend, self.rate);
        for (left, right) in left
            .chunks_mut(MIX_FRAMES)
            .zip(right.chunks_mut(MIX_FRAMES))
        {
            let mix = &mut self.mix[..left.len()];
            mix.fill(0.0);
            self.manual.render::<W>(&registration, &self.table, mix);
            self.chain.ramp(&chain, mix.len());
            for ((left, right), &sample) in left.iter_mut().zip(right.iter_mut()).zip(mix.iter()) {
                let [l, r] = self.chain.next(&chain, &self.table, sample);
                *left = output(l * level);
                *right = output(r * level);
            }
        }
    }
}

impl<W: Wheels> Processor for Drawbar<W> {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.chain.prepare(self.rate);
        self.chain.reset(&self.params);
    }

    fn reset(&mut self) {
        self.bend = 0.0;
        self.manual.reset();
        self.chain.reset(&self.params);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
