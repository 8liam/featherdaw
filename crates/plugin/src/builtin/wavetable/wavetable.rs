//! The Wavetable processor and its factory.

use super::config::*;
use super::decimator::Taps;
use super::params::*;
use super::patch::Patch;
use super::preview::{Frames, overview};
use super::tables::TableSet;
use super::voice::{Glide, Voice, render};
use crate::builtin::factory::apply_params;
use crate::builtin::instrument::{
    DEFAULT_RATE, Noise, VoiceExpression, Voices, bend_semitones, defaults, descriptors, info,
    matches_note, output, set,
};
use crate::builtin::segments::{self, Segmented};
use crate::builtin::wavetable_file::{self, IMPORTED};
use crate::config::CHANNELS;
use crate::{
    Controller, EventKind, NoteEvent, NoteExpressionEvent, ParamDescriptor, ParamId, PluginError,
    ProcessBlock, ProcessSetup, Processor, ProcessorFactory, ProcessorInfo, ProcessorInstance,
    ProcessorState, StateBlob,
};

pub(in crate::builtin) fn factory() -> impl ProcessorFactory {
    WavetableFactory(info(WAVETABLE_ID, NAME))
}

struct WavetableFactory(ProcessorInfo);

impl ProcessorFactory for WavetableFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let tables = TableSet::new(wavetable_file::load(&state.blob)?);
        let imported = tables.imported().each_ref().map(|table| {
            table
                .as_ref()
                .map(|table| Frames::from(overview(table.as_ref())))
        });
        let mut processor = WavetableSynth::new(tables);
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(WavetableController {
                params,
                blob: state.blob.clone(),
                imported,
            }),
        })
    }
}

/// Keeps the imported files' paths in saved state, and their frames for the
/// editor.
struct WavetableController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
    imported: [Option<Frames>; IMPORTED],
}

impl Controller for WavetableController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn imported_frames(&self, oscillator: usize) -> Option<Frames> {
        self.imported.get(oscillator)?.clone()
    }
}

/// A held key and the expression it returns with.
#[derive(Clone, Copy)]
struct Held {
    note: NoteEvent,
    expression: VoiceExpression,
}

/// Keys held in the mono modes, most recent last.
struct HeldNotes {
    notes: [Option<Held>; HELD_NOTES],
    len: usize,
}

impl HeldNotes {
    fn push(&mut self, note: NoteEvent) {
        self.remove(note);
        if self.len == HELD_NOTES {
            self.notes.copy_within(1.., 0);
            self.len -= 1;
        }
        self.notes[self.len] = Some(Held {
            note,
            expression: VoiceExpression::default(),
        });
        self.len += 1;
    }

    fn remove(&mut self, note: NoteEvent) {
        let mut write = 0;
        for index in 0..self.len {
            let held = self.notes[index];
            if held.is_some_and(|held| !matches_note(held.note, note)) {
                self.notes[write] = held;
                write += 1;
            }
        }
        self.len = write;
    }

    fn express(&mut self, event: &NoteExpressionEvent) {
        for held in self.notes[..self.len].iter_mut().flatten() {
            if event.is_for(&held.note) {
                held.expression.apply(event);
            }
        }
    }

    fn last(&self) -> Option<Held> {
        self.len.checked_sub(1).and_then(|index| self.notes[index])
    }
}

/// The bend a note on `channel` hears: the master channel's, plus its own
/// when it plays on another, as MPE does.
fn channel_bend(bends: &[f64; MIDI_CHANNELS], channel: u8) -> f64 {
    let master = bends[MASTER_CHANNEL];
    match usize::from(channel) {
        MASTER_CHANNEL => master,
        channel => master + bends.get(channel).copied().unwrap_or(0.0),
    }
}

struct WavetableSynth {
    rate: f64,
    tempo: f64,
    params: [f64; PARAM_COUNT],
    tables: TableSet,
    taps: Taps,
    voices: Voices<Voice>,
    held: HeldNotes,
    /// Pitch bend of each MIDI channel, in semitones.
    bends: [f64; MIDI_CHANNELS],
    last_key: Option<f64>,
    /// Phases of the LFOs that do not restart with each note.
    free_lfo: [f64; LFOS],
    noise: Noise,
}

impl WavetableSynth {
    fn new(tables: TableSet) -> Self {
        Self {
            rate: DEFAULT_RATE,
            tempo: 0.0,
            params: defaults(&SPECS),
            tables,
            taps: Taps::new(),
            voices: Voices::default(),
            held: HeldNotes {
                notes: [None; HELD_NOTES],
                len: 0,
            },
            bends: [0.0; MIDI_CHANNELS],
            last_key: None,
            free_lfo: [0.0; LFOS],
            noise: Noise::default(),
        }
    }

    fn patch(&self) -> Patch {
        Patch::new(&self.params, self.rate, self.tempo)
    }

    fn mode(&self) -> usize {
        self.params[VOICE_MODE] as usize
    }

    fn glide_frames(&self) -> f64 {
        self.params[GLIDE] * 0.001 * self.rate
    }

    fn note_on(&mut self, note: NoteEvent) {
        let patch = self.patch();
        let key = note.pitch();
        let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        let glide = self.glide_frames();
        if self.mode() == MODE_POLY {
            let from = self.last_key;
            let limit = self.params[POLYPHONY] as usize;
            let slot = self.voices.start(note, limit);
            slot.data.start(
                &patch,
                key,
                velocity,
                Glide {
                    from,
                    frames: glide,
                },
                self.free_lfo,
                &mut self.noise,
            );
        } else {
            let legato = self.mode() == MODE_LEGATO && self.held.len > 0;
            self.held.push(note);
            for slot in &mut self.voices.slots[1..] {
                slot.amp.release();
            }
            let slot = &mut self.voices.slots[0];
            if slot.amp.active() {
                slot.note = Some(note);
                slot.expression = VoiceExpression::default();
                slot.data.retarget(&patch, key, velocity, glide, !legato);
                if !legato {
                    slot.amp.trigger();
                }
            } else {
                let from = self.last_key;
                let slot = self.voices.start(note, 1);
                slot.data.start(
                    &patch,
                    key,
                    velocity,
                    Glide {
                        from,
                        frames: glide,
                    },
                    self.free_lfo,
                    &mut self.noise,
                );
            }
        }
        self.last_key = Some(key);
    }

    fn note_off(&mut self, note: NoteEvent) {
        if self.mode() == MODE_POLY {
            self.voices.release(Some(note));
            return;
        }
        let was = self.held.last();
        self.held.remove(note);
        match self.held.last() {
            None => self.voices.release(None),
            Some(back) if was.is_some_and(|was| matches_note(was.note, note)) => {
                let Held {
                    note: back,
                    expression,
                } = back;
                let patch = self.patch();
                let glide = self.glide_frames();
                let retrigger = self.mode() != MODE_LEGATO;
                let slot = &mut self.voices.slots[0];
                if slot.amp.active() {
                    slot.note = Some(back);
                    slot.expression = expression;
                    let velocity = f64::from(back.velocity.clamp(0.0, 1.0));
                    slot.data
                        .retarget(&patch, back.pitch(), velocity, glide, retrigger);
                    if retrigger {
                        slot.amp.trigger();
                    }
                }
                self.last_key = Some(back.pitch());
            }
            Some(_) => {}
        }
    }

    fn release_all(&mut self) {
        self.held.len = 0;
        self.voices.release(None);
    }
}

impl Segmented for WavetableSynth {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => self.release_all(),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => {
                self.held.express(event);
                self.voices.express(event);
            }
            EventKind::PitchBend { channel, value } => {
                if let Some(bend) = self.bends.get_mut(usize::from(channel)) {
                    *bend = bend_semitones(value);
                }
            }
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let patch = self.patch();
        for (phase, lfo) in self.free_lfo.iter_mut().zip(&patch.lfos) {
            *phase = (*phase + lfo.step * left.len() as f64).fract();
        }
        for slot in &mut self.voices.slots {
            if let Some(note) = slot.note
                && slot.amp.active()
            {
                let bend = channel_bend(&self.bends, note.channel);
                render(slot, &patch, &self.tables, &self.taps, bend, left, right);
            }
        }
        let level = self.params[LEVEL] as f32;
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample *= level;
        }
    }
}

impl Processor for WavetableSynth {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
        self.held.len = 0;
        self.bends = [0.0; MIDI_CHANNELS];
        self.last_key = None;
        self.free_lfo = [0.0; LFOS];
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.tempo = block.transport.tempo;
        segments::run(self, block);
        let [left, right] = &mut block.outputs;
        for sample in left.iter_mut().chain(right.iter_mut()) {
            let clipped = output(f64::from(*sample));
            *sample = if clipped.abs() < f32::MIN_POSITIVE {
                0.0
            } else {
                clipped
            };
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
