//! The Prism processor, its factory and its controller.

use super::config::*;
use super::fx::FxChain;
use super::params::*;
use super::patch::Patch;
use super::tables::{TableSet, Wavetable};
use super::voice::{Shared, Voice};
use crate::builtin::factory::apply_params;
use crate::builtin::instrument::{
    DEFAULT_RATE, bend_semitones, defaults, descriptors, info, matches_note, output, set,
};
use crate::builtin::segments::{self, Segmented};
use crate::builtin::wavetable_file;
use crate::config::CHANNELS;
use crate::{
    Controller, EventKind, NoteEvent, ParamDescriptor, ParamId, PluginError, ProcessBlock,
    ProcessSetup, Processor, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
    StateBlob, TransportInfo,
};

pub(in crate::builtin) fn factory() -> impl ProcessorFactory {
    PrismFactory(info(PRISM_ID, NAME))
}

struct PrismFactory(ProcessorInfo);

impl ProcessorFactory for PrismFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let user = wavetable_file::load(&state.blob)?
            .map(|cycles| cycles.map(|cycles| Wavetable::from_cycles(&cycles)));
        let mut processor = Prism::new(TableSet::new(user), FxChain::new()?);
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(PrismController {
                params,
                blob: state.blob.clone(),
            }),
        })
    }
}

/// Keeps the imported wavetable's path in saved state.
struct PrismController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
}

impl Controller for PrismController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }
}

/// Keys held in the mono modes, most recent last.
struct HeldNotes {
    notes: [Option<NoteEvent>; HELD_NOTES],
    len: usize,
}

impl HeldNotes {
    fn push(&mut self, note: NoteEvent) {
        if self.len == HELD_NOTES {
            self.notes.copy_within(1.., 0);
            self.len -= 1;
        }
        self.notes[self.len] = Some(note);
        self.len += 1;
    }

    fn remove(&mut self, note: NoteEvent) {
        let mut write = 0;
        for index in 0..self.len {
            let held = self.notes[index];
            if held.is_some_and(|held| !matches_note(held, note)) {
                self.notes[write] = held;
                write += 1;
            }
        }
        self.len = write;
    }

    fn last(&self) -> Option<NoteEvent> {
        self.len.checked_sub(1).and_then(|index| self.notes[index])
    }
}

pub(super) struct Prism {
    rate: f64,
    params: [f64; PARAM_COUNT],
    patch: Patch,
    tables: TableSet,
    voices: Box<[Voice; POLYPHONY]>,
    held: HeldNotes,
    last_key: Option<f64>,
    age: u64,
    /// Pitch bend in semitones.
    bend: f64,
    /// The pitch wheel, -1.0 to 1.0, as a modulation source.
    wheel: f64,
    transport: TransportInfo,
    /// Frames rendered since the start of the current block.
    block_frame: usize,
    /// Cycles each LFO has run, shared by voices that do not retrigger.
    lfo_cycles: [f64; LFOS],
    /// Cycles per frame of each LFO in the current control block.
    lfo_rates: [f64; LFOS],
    fx: FxChain,
}

impl Prism {
    fn new(tables: TableSet, fx: FxChain) -> Self {
        let params = defaults(&SPECS);
        Self {
            rate: DEFAULT_RATE,
            patch: Patch::new(&params, DEFAULT_RATE),
            params,
            tables,
            voices: Box::new(std::array::from_fn(|_| Voice::default())),
            held: HeldNotes {
                notes: [None; HELD_NOTES],
                len: 0,
            },
            last_key: None,
            age: 0,
            bend: 0.0,
            wheel: 0.0,
            transport: TransportInfo::default(),
            block_frame: 0,
            lfo_cycles: [0.0; LFOS],
            lfo_rates: [0.0; LFOS],
            fx,
        }
    }

    fn mode(&self) -> usize {
        self.params[VOICE_MODE] as usize
    }

    fn start(&mut self, note: NoteEvent) {
        let key = note.pitch();
        let glides = self.params[GLIDE] > 0.0;
        self.age = self.age.wrapping_add(1);
        if self.mode() == VOICE_POLY {
            // Legato glides only out of a note still held.
            let held = !self.patch.legato
                || self
                    .voices
                    .iter()
                    .any(|voice| voice.active() && !voice.released());
            let from = if glides && held {
                self.last_key.unwrap_or(key)
            } else {
                key
            };
            let limit = (self.params[VOICE_LIMIT] as usize).clamp(1, POLYPHONY);
            let slot = self.voices[..limit]
                .iter()
                .enumerate()
                .min_by_key(|(_, voice)| (voice.active(), !voice.released(), voice.age))
                .map_or(0, |(index, _)| index);
            self.voices[slot].start(note, from, self.age, &self.patch, &self.lfo_cycles);
        } else {
            let retrigger = self.mode() == VOICE_MONO && !self.patch.legato;
            // Always Glide slides into a fresh note from the last one too.
            let from = if glides && self.patch.always_glide {
                self.last_key.unwrap_or(key)
            } else {
                key
            };
            let voice = &mut self.voices[0];
            if voice.active() && !voice.released() {
                voice.retarget(note, glides, retrigger);
            } else {
                voice.start(note, from, self.age, &self.patch, &self.lfo_cycles);
            }
        }
        self.last_key = Some(key);
    }

    fn stop(&mut self, note: NoteEvent) {
        if self.mode() == VOICE_POLY {
            for voice in self.voices.iter_mut() {
                if voice.note.is_some_and(|start| matches_note(start, note)) {
                    voice.release();
                }
            }
            return;
        }
        self.held.remove(note);
        if self.voices[0]
            .note
            .is_some_and(|start| matches_note(start, note))
        {
            match self.held.last() {
                Some(next) => self.start(next),
                None => self.voices[0].release(),
            }
        }
    }

    /// Moves the LFOs to the start of a control block `len` frames long.
    fn advance_lfos(&mut self, len: usize) {
        let transport = self.transport;
        let tempo = if transport.tempo > 0.0 {
            transport.tempo
        } else {
            FALLBACK_TEMPO
        };
        let beats_per_frame = tempo / SECONDS_PER_MINUTE / self.rate;
        for (rate, lfo) in self.lfo_rates.iter_mut().zip(&self.patch.lfos) {
            *rate = if lfo.sync {
                beats_per_frame / lfo.beats
            } else {
                lfo.hz / self.rate
            };
        }
        for (cycles, lfo) in self.lfo_cycles.iter_mut().zip(&self.patch.lfos) {
            if lfo.sync && transport.playing {
                let beats = transport.position_beats + self.block_frame as f64 * beats_per_frame;
                *cycles = beats / lfo.beats;
            } else if lfo.sync {
                *cycles += len as f64 * beats_per_frame / lfo.beats;
            } else {
                *cycles += len as f64 * lfo.hz / self.rate;
            }
        }
    }
}

impl Segmented for Prism {
    fn event(&mut self, kind: &EventKind) {
        match *kind {
            EventKind::NoteOn(note) => {
                if self.mode() != VOICE_POLY {
                    self.held.push(note);
                }
                self.start(note);
            }
            EventKind::NoteOff(note) => self.stop(note),
            EventKind::AllNotesOff => {
                self.held.len = 0;
                self.last_key = None;
                self.voices.iter_mut().for_each(Voice::release);
            }
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => {
                for voice in &mut self.voices {
                    if !voice.released() && voice.note.is_some_and(|note| event.is_for(&note)) {
                        voice.expression.apply(event);
                    }
                }
            }
            EventKind::PitchBend { value, .. } => {
                self.bend = bend_semitones(value);
                self.wheel = f64::from(value.clamp(-1.0, 1.0));
            }
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let mut start = 0;
        while start < left.len() {
            let len = CONTROL_FRAMES.min(left.len() - start);
            self.advance_lfos(len);
            let (l, r) = (
                &mut left[start..start + len],
                &mut right[start..start + len],
            );
            let shared = Shared {
                lfo_cycles: self.lfo_cycles,
                lfo_rates: self.lfo_rates,
                bend: if self.patch.tune == 0.0 {
                    self.bend
                } else {
                    self.bend + self.patch.tune
                },
                wheel: self.wheel,
            };
            for voice in self.voices.iter_mut() {
                voice.render(l, r, &self.patch, &self.tables, &shared);
            }
            start += len;
            self.block_frame += len;
        }
        // Effects follow the newest sounding voice's modulation.
        let newest = self
            .voices
            .iter()
            .filter(|voice| voice.active())
            .max_by_key(|voice| voice.age)
            .map_or([0.0; FX_DESTS], |voice| voice.fx_mods);
        self.fx.modulate(&newest, &self.params);
        self.fx.process(left, right, self.transport);
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample = output(f64::from(*sample));
        }
    }
}

impl Processor for Prism {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.patch = Patch::new(&self.params, self.rate);
        self.fx.prepare(setup);
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(Voice::silence);
        self.held.len = 0;
        self.last_key = None;
        self.bend = 0.0;
        self.wheel = 0.0;
        self.lfo_cycles = [0.0; LFOS];
        self.age = 0;
        self.fx.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.transport = block.transport;
        self.block_frame = 0;
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let index = id.0 as usize;
        if index >= PARAM_COUNT {
            return;
        }
        let mode = self.params[VOICE_MODE];
        set(&SPECS, &mut self.params, id, value);
        self.fx.set(index, self.params[index]);
        self.patch = Patch::new(&self.params, self.rate);
        if self.params[VOICE_MODE] != mode {
            self.voices.iter_mut().for_each(Voice::silence);
            self.held.len = 0;
        }
    }
}
