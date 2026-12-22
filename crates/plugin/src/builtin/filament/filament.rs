//! The Filament processor and its factory.

use std::sync::Arc;

use super::config::*;
use super::file;
use super::layout::{Ridge, ridge};
use super::map::PartialMap;
use super::params::*;
use super::patch::Patch;
use super::sources::GENERATED_MAPS;
use super::spectrum::Synth;
use super::voice::{Lists, Start, Surroundings, Voice};
use crate::builtin::factory::apply_params;
use crate::builtin::instrument::{
    DEFAULT_RATE, Noise, bend_semitones, defaults, descriptors, info, matches_note, set,
};
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    Controller, EventKind, NoteEvent, ParamDescriptor, ParamId, PluginError, ProcessBlock,
    ProcessSetup, Processor, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
    StateBlob,
};

pub(in crate::builtin) fn factory() -> impl ProcessorFactory {
    FilamentFactory(info(FILAMENT_ID, NAME))
}

struct FilamentFactory(ProcessorInfo);

impl ProcessorFactory for FilamentFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let map = file::load(&state.blob);
        let ridge = map.as_deref().map(|map| Ridge::from(ridge(map)));
        let mut processor = Filament::new(map);
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(FilamentController {
                params,
                blob: state.blob.clone(),
                ridge,
            }),
        })
    }
}

/// Keeps the file's path in saved state, and its picture for the editor.
struct FilamentController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
    ridge: Option<Ridge>,
}

impl Controller for FilamentController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn imported_frames(&self, oscillator: usize) -> Option<Ridge> {
        self.ridge.clone().filter(|_| oscillator == 0)
    }
}

struct Filament {
    rate: f64,
    tempo: f64,
    params: [f64; PARAM_COUNT],
    /// The generated sources. Held so they are built with the processor,
    /// never on the audio thread.
    generated: &'static [Arc<PartialMap>; GENERATED],
    /// The file, or the first generated source without one.
    file: Arc<PartialMap>,
    synth: Synth,
    lists: Lists,
    voices: Vec<Voice>,
    age: u64,
    /// Pitch bend of each MIDI channel, in semitones.
    bends: [f64; MIDI_CHANNELS],
    last_key: Option<f64>,
    /// Phases of the LFOs that do not restart with each note.
    free_lfo: [f64; LFOS],
    noise: Noise,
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

/// Straight up to the knee, then bent so it never passes 1.
fn limit(sample: f32) -> f32 {
    let level = f64::from(sample.abs());
    let limited = if level <= LIMIT_KNEE {
        level
    } else {
        let room = 1.0 - LIMIT_KNEE;
        let over = (level - LIMIT_KNEE) / room;
        LIMIT_KNEE + room * over / (1.0 + over)
    } as f32;
    if limited < f32::MIN_POSITIVE {
        0.0
    } else {
        limited.copysign(sample)
    }
}

impl Filament {
    fn new(file: Option<Arc<PartialMap>>) -> Self {
        let synth = Synth::new(DEFAULT_RATE);
        let generated = &*GENERATED_MAPS;
        Self {
            rate: DEFAULT_RATE,
            tempo: 0.0,
            params: defaults(&SPECS),
            generated,
            file: file.unwrap_or_else(|| Arc::clone(&generated[0])),
            voices: (0..VOICES).map(|_| Voice::new(synth.hop())).collect(),
            synth,
            lists: Lists::new(),
            age: 0,
            bends: [0.0; MIDI_CHANNELS],
            last_key: None,
            free_lfo: [0.0; LFOS],
            noise: Noise::default(),
        }
    }

    fn silence(&mut self) {
        for voice in &mut self.voices {
            voice.note = None;
            voice.amp = Default::default();
        }
    }

    fn note_on(&mut self, note: NoteEvent) {
        let patch = Patch::new(&self.params, self.rate, self.tempo);
        let limit = (self.params[POLYPHONY] as usize).clamp(1, VOICES);
        let index = self.voices[..limit]
            .iter()
            .enumerate()
            .min_by_key(|(_, voice)| (voice.amp.active(), !voice.amp.released(), voice.age))
            .map_or(0, |(index, _)| index);
        self.age = self.age.saturating_add(1);
        let key = note.pitch();
        let from = self.last_key.map_or(0.0, |last| (last - key) / SEMITONES);
        self.last_key = Some(key);
        let start = Start {
            note,
            age: self.age,
            glide: (from, self.params[GLIDE] * 0.001 * self.rate),
            free_lfo: self.free_lfo,
        };
        let around = Surroundings {
            patch: &patch,
            map: self.generated.get(patch.source).unwrap_or(&self.file),
            bend: channel_bend(&self.bends, note.channel),
        };
        self.voices[index].start(
            &around,
            start,
            &mut self.noise,
            &mut self.synth,
            &mut self.lists,
        );
    }

    fn note_off(&mut self, note: Option<NoteEvent>) {
        for voice in &mut self.voices {
            if note.is_none_or(|end| voice.note.is_some_and(|start| matches_note(start, end))) {
                voice.amp.release();
            }
        }
    }
}

impl Segmented for Filament {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(Some(note)),
            EventKind::AllNotesOff => self.note_off(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => {
                for voice in &mut self.voices {
                    if voice.note.is_some_and(|note| event.is_for(&note)) {
                        voice.expression.apply(event);
                    }
                }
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
        let patch = Patch::new(&self.params, self.rate, self.tempo);
        for (phase, lfo) in self.free_lfo.iter_mut().zip(&patch.lfos) {
            *phase = (*phase + lfo.step * left.len() as f64).fract();
        }
        let map = self.generated.get(patch.source).unwrap_or(&self.file);
        for voice in &mut self.voices {
            let Some(note) = voice.note else {
                continue;
            };
            let around = Surroundings {
                patch: &patch,
                map,
                bend: channel_bend(&self.bends, note.channel),
            };
            voice.render(
                &around,
                &mut self.noise,
                &mut self.synth,
                &mut self.lists,
                [left, right],
            );
        }
        let level = self.params[LEVEL] as f32;
        for sample in left.iter_mut().chain(right) {
            *sample = limit(*sample * level);
        }
    }
}

impl Processor for Filament {
    fn prepare(&mut self, setup: &ProcessSetup) {
        let rate = f64::from(setup.sample_rate.max(1));
        if rate != self.rate {
            self.rate = rate;
            self.synth = Synth::new(rate);
            let hop = self.synth.hop();
            self.voices = (0..VOICES).map(|_| Voice::new(hop)).collect();
        }
    }

    fn reset(&mut self) {
        self.silence();
        self.bends = [0.0; MIDI_CHANNELS];
        self.last_key = None;
        self.free_lfo = [0.0; LFOS];
        self.noise = Noise::default();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.tempo = block.transport.tempo;
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}

/// A Filament playing `map` as its file, as a playable instance.
#[cfg(test)]
pub(super) fn test_instance(map: Option<Arc<PartialMap>>, rate: u32) -> ProcessorInstance {
    let params = descriptors(&SPECS);
    let mut processor = Filament::new(map);
    processor.prepare(&ProcessSetup {
        sample_rate: rate,
        max_block_frames: crate::builtin::probe::BLOCK,
    });
    let (source, file) = PLAYS_FILE;
    processor.set_param(source, file);
    ProcessorInstance {
        processor: Box::new(processor),
        controller: Box::new(FilamentController {
            params,
            blob: StateBlob::default(),
            ridge: None,
        }),
    }
}
