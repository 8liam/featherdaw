//! Drum Pads: 16 sample pads, each with its own key, tune, gain, pan, ADSR,
//! choke group and up to four velocity layers. The blob holds the sample
//! files; every pad setting is a parameter. Files decode in factory
//! creation, never on the audio thread.

mod layout;
pub(super) use layout::layout;
mod config;
mod state;
#[cfg(test)]
mod tests;

use super::instrument::*;
use super::sample_kit::{Bank, BlobController, CUT_FADE_MS, Field, Playhead, balance, load};
use super::sampler::sample::Sample;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    EventKind, NoteEvent, ParamDescriptor, ParamId, PluginError, ProcessBlock, ProcessSetup,
    Processor, ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use crate::ParamUnit::{Milliseconds, None as Unitless, Percent, Semitones};
use Scale::{Linear, Log, Steps, Toggle};
use config::{FIRST_KEY, HAT_GROUP, HAT_PADS, VOICES};
pub use config::{MAX_PAD_LAYERS, PAD_COUNT};
pub use state::{PadError, PadKit, PadSamples};

pub const PADS_ID: &str = "openstudio.pads";

const GLOBALS: [Param; 2] = [
    Param("One Shot", 0.0, 1.0, 1.0, Toggle),
    Param("Level", 0.0, 1.0, 0.85, Linear(Percent)),
];
const FIELDS: [Param; 9] = [
    Param("Key", 0.0, 127.0, FIRST_KEY, Steps(Unitless)),
    Param("Tune", -24.0, 24.0, 0.0, Linear(Semitones)),
    Param("Gain", 0.0, 1.0, 0.8, Linear(Percent)),
    Param("Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Attack", 0.5, 2_000.0, 0.5, Log(Milliseconds)),
    Param("Decay", 1.0, 5_000.0, 300.0, Log(Milliseconds)),
    Param("Sustain", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("Release", 1.0, 5_000.0, 120.0, Log(Milliseconds)),
    Param("Choke Group", 0.0, 8.0, 0.0, Steps(Unitless)),
];
const BANK: Bank = Bank {
    globals: &GLOBALS,
    fields: &FIELDS,
    count: PAD_COUNT,
    group: "Pad",
    default_for: pad_default,
};

const ONE_SHOT: usize = 0;
const LEVEL: usize = 1;
const KEY: Field = 0;
const TUNE: Field = 1;
const GAIN: Field = 2;
const PAN: Field = 3;
const ATTACK: Field = 4;
const CHOKE: Field = 8;

/// Pads sit on consecutive keys from C1 (MIDI 36); the hi-hats choke each other.
fn pad_default(pad: usize, field: Field, default: f64) -> f64 {
    match field {
        KEY => FIRST_KEY + pad as f64,
        CHOKE if HAT_PADS.contains(&pad) => HAT_GROUP,
        _ => default,
    }
}

/// Id of `field` of `pad`, for tests and callers that address pads by index.
pub fn pad_param(pad: usize, field: usize) -> ParamId {
    ParamId(BANK.id(pad, field) as u32)
}

pub(super) fn factory() -> impl ProcessorFactory {
    PadsFactory(info(PADS_ID, "Drum Pads"))
}

struct PadsFactory(ProcessorInfo);

impl ProcessorFactory for PadsFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let kit = PadKit::from_blob(&state.blob).ok_or_else(|| PluginError::InvalidState {
            id: ProcessorId::new(PADS_ID),
            reason: "expected a drum pads JSON blob".into(),
        })?;
        let samples = kit
            .pads
            .iter()
            .map(|pad| pad.layers.iter().filter_map(|layer| load(layer)).collect())
            .collect();
        let params = BANK.descriptors();
        let mut processor = Pads::new(samples, params.clone());
        for param in &params {
            let value = state.param(param.id).unwrap_or(param.default);
            processor.set_param(param.id, value);
        }
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(BlobController {
                params,
                blob: state.blob.clone(),
                overview: None,
            }),
        })
    }
}

#[derive(Default)]
struct PadVoice {
    head: Playhead,
    pad: usize,
    layer: usize,
    gains: [f64; CHANNELS],
}

struct Pads {
    /// Decoded layers of each pad; a file that failed to load is left out.
    samples: Vec<Vec<Sample>>,
    params: Vec<f64>,
    limits: Vec<ParamDescriptor>,
    rate: f64,
    voices: Voices<PadVoice>,
}

impl Pads {
    fn new(samples: Vec<Vec<Sample>>, limits: Vec<ParamDescriptor>) -> Self {
        Self {
            samples,
            params: limits.iter().map(|param| param.default).collect(),
            limits,
            rate: DEFAULT_RATE,
            voices: Voices::default(),
        }
    }

    fn field(&self, pad: usize, field: Field) -> f64 {
        self.params[BANK.id(pad, field)]
    }

    fn note_on(&mut self, note: NoteEvent) {
        let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        let detune = cents_ratio(note.fine_pitch);
        for pad in 0..self.samples.len() {
            let layers = self.samples[pad].len();
            if layers == 0 || self.field(pad, KEY) as u8 != note.key {
                continue;
            }
            let group = self.field(pad, CHOKE);
            if group > 0.0 {
                let fade = CUT_FADE_MS * 0.001 * self.rate;
                for slot in &mut self.voices.slots {
                    if slot.amp.active() && self.params[BANK.id(slot.data.pad, CHOKE)] == group {
                        slot.data.head.cut(fade);
                    }
                }
            }
            let layer = ((velocity * layers as f64) as usize).min(layers - 1);
            let sample = &self.samples[pad][layer];
            let step = sample.rate / self.rate * ratio(self.field(pad, TUNE)) * detune;
            let end = sample.frames.len();
            let gain = self.field(pad, GAIN) * velocity;
            let [left, right] = balance(self.field(pad, PAN));
            let slot = self.voices.start(note, VOICES);
            slot.data = PadVoice {
                head: Playhead::start(0, end, step),
                pad,
                layer,
                gains: [left * gain, right * gain],
            };
        }
    }
}

impl Segmented for Pads {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) if self.params[ONE_SHOT] == 0.0 => {
                self.voices.release(Some(note));
            }
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteOff(_) | EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let level = self.params[LEVEL];
        for slot in &mut self.voices.slots {
            if slot.note.is_none() {
                continue;
            }
            let pad = slot.data.pad;
            let Some(sample) = self
                .samples
                .get(pad)
                .and_then(|layers| layers.get(slot.data.layer))
            else {
                continue;
            };
            let first = BANK.id(pad, ATTACK);
            let amp = Adsr::new(
                std::array::from_fn(|index| self.params[first + index]),
                self.rate,
            );
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if !slot.amp.active() {
                    break;
                }
                let Some(frame) = slot.data.head.read(sample) else {
                    slot.amp = Envelope::default();
                    break;
                };
                let gain = slot.amp.next(amp) * level;
                *left += (frame[0] * slot.data.gains[0] * gain) as f32;
                *right += (frame[1] * slot.data.gains[1] * gain) as f32;
            }
        }
        for sample in left.iter_mut().chain(right) {
            *sample = output(f64::from(*sample));
        }
    }
}

impl Processor for Pads {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let index = id.0 as usize;
        if let (Some(slot), Some(limit)) = (self.params.get_mut(index), self.limits.get(index)) {
            *slot = limit.clamp(value);
        }
    }
}
