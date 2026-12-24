//! The Xenology processor and its factory.

use super::config::*;
use super::fx::Fx;
use super::params::*;
use super::voice::{Tone, Voice};
use super::waves::{WaveBank, bank};
use crate::builtin::factory::apply_params;
use crate::builtin::instrument::{
    DEFAULT_RATE, Noise, bend_semitones, defaults, descriptors, info, matches_note, output, set,
};
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::registry::ParamController;
use crate::{
    EventKind, NoteEvent, ParamId, PluginError, ProcessBlock, ProcessSetup, Processor,
    ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState, TransportInfo,
};

pub(in crate::builtin) fn factory() -> impl ProcessorFactory {
    XenologyFactory(info(XENOLOGY_ID, NAME))
}

struct XenologyFactory(ProcessorInfo);

impl ProcessorFactory for XenologyFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let mut processor = Xenology::new(bank(), Fx::new()?);
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(ParamController::new(params)),
        })
    }
}

/// Keys held in the mono modes, most recent last.
struct HeldNotes {
    notes: [Option<NoteEvent>; HELD_NOTES],
    len: usize,
}

impl HeldNotes {
    fn push(&mut self, note: NoteEvent) {
        self.remove(note);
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

pub(super) struct Xenology {
    rate: f64,
    params: [f64; PARAM_COUNT],
    bank: &'static WaveBank,
    fx: Fx,
    voices: [Voice; VOICES],
    held: HeldNotes,
    age: u64,
    bend: f64,
    transport: TransportInfo,
    last_key: Option<f64>,
    noise: Noise,
}

impl Xenology {
    fn new(bank: &'static WaveBank, fx: Fx) -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            bank,
            fx,
            voices: std::array::from_fn(|index| Voice::new(index as u32 + 1)),
            held: HeldNotes {
                notes: [None; HELD_NOTES],
                len: 0,
            },
            age: 0,
            bend: 0.0,
            transport: TransportInfo::default(),
            last_key: None,
            noise: Noise::default(),
        }
    }

    fn tone(&self) -> Tone {
        Tone::new(&self.params, self.rate, self.transport.tempo, self.bend)
    }

    fn mode(&self) -> usize {
        self.params[VOICE_MODE] as usize
    }

    fn unison(&self) -> usize {
        (self.params[UNISON] as usize).clamp(1, MAX_UNISON)
    }

    fn glide_frames(&self) -> f64 {
        self.params[PORTAMENTO] * 0.001 * self.rate
    }

    /// Detune in semitones and pan of unison copy `copy` of `count`.
    fn spread(&self, copy: usize, count: usize) -> (f64, f64) {
        if count < 2 {
            return (0.0, 0.0);
        }
        let position = copy as f64 / (count - 1) as f64 * 2.0 - 1.0;
        let detune = position * self.params[UNISON_DETUNE] * 0.5 / 100.0;
        (detune, position * UNISON_PAN)
    }

    /// A free voice, else the oldest releasing one, else the oldest.
    fn allocate(&mut self) -> usize {
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, voice)| (voice.active(), !voice.released(), voice.age))
            .map_or(0, |(index, _)| index)
    }

    fn note_on(&mut self, note: NoteEvent) {
        let tone = self.tone();
        let key = f64::from(note.key);
        let velocity = (f64::from(note.velocity.clamp(0.0, 1.0)) * 127.0)
            .round()
            .max(1.0);
        if !tone.plays_any(key, velocity) {
            return;
        }
        let count = self.unison();
        let glide = self.glide_frames();
        if self.mode() == MODE_POLY {
            let from = self.last_key;
            for copy in 0..count {
                let (detune, pan) = self.spread(copy, count);
                let index = self.allocate();
                self.age += 1;
                let voice = &mut self.voices[index];
                voice.stop();
                voice.age = self.age;
                voice.start(&tone, note, from, glide, detune, pan, &mut self.noise);
            }
        } else {
            let legato = self.mode() == MODE_LEGATO
                && self.held.len > 0
                && self.voices[..count].iter().any(Voice::active);
            self.held.push(note);
            for voice in &mut self.voices[count..] {
                voice.release();
            }
            for copy in 0..count {
                let (detune, pan) = self.spread(copy, count);
                let voice = &mut self.voices[copy];
                if legato {
                    voice.glide_to(note.pitch(), glide, note);
                } else {
                    let from = voice.active().then(|| voice.key());
                    voice.start(&tone, note, from, glide, detune, pan, &mut self.noise);
                }
            }
        }
        self.last_key = Some(note.pitch());
    }

    fn note_off(&mut self, note: NoteEvent) {
        if self.mode() == MODE_POLY {
            for voice in &mut self.voices {
                if voice.note.is_some_and(|start| matches_note(start, note)) {
                    voice.release();
                }
            }
            return;
        }
        let was = self.held.last();
        self.held.remove(note);
        let count = self.unison();
        match self.held.last() {
            None => {
                for voice in &mut self.voices[..count] {
                    voice.release();
                }
            }
            Some(back) if was.is_some_and(|was| matches_note(was, note)) => {
                let glide = self.glide_frames();
                let key = back.pitch();
                if self.mode() == MODE_LEGATO {
                    for voice in &mut self.voices[..count] {
                        voice.glide_to(key, glide, back);
                    }
                } else {
                    let tone = self.tone();
                    for copy in 0..count {
                        let (detune, pan) = self.spread(copy, count);
                        let voice = &mut self.voices[copy];
                        let from = voice.active().then(|| voice.key());
                        voice.start(&tone, back, from, glide, detune, pan, &mut self.noise);
                    }
                }
                self.last_key = Some(key);
            }
            Some(_) => {}
        }
    }

    fn release_all(&mut self) {
        self.held.len = 0;
        for voice in &mut self.voices {
            voice.release();
        }
    }
}

impl Segmented for Xenology {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => self.release_all(),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => {
                for voice in &mut self.voices {
                    if !voice.released() && voice.note.is_some_and(|note| event.is_for(&note)) {
                        voice.expression.apply(event);
                    }
                }
            }
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        if !self.voices.iter().any(Voice::active) {
            return;
        }
        let tone = self.tone();
        for voice in &mut self.voices {
            if voice.active() {
                voice.render(&tone, self.bank, left, right);
            }
        }
        let level = self.params[LEVEL] as f32;
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample *= level;
        }
    }
}

impl Processor for Xenology {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.fx.prepare(setup);
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.stop();
        }
        self.held.len = 0;
        self.last_key = None;
        self.fx.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.transport = block.transport;
        segments::run(self, block);
        let [left, right] = &mut block.outputs;
        self.fx.process(left, right, block.transport);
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
        let index = id.0 as usize;
        if let Some(&value) = self.params.get(index) {
            self.fx.set(index, value);
        }
    }
}
