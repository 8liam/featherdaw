//! Loop Slicer: plays the slices of one loop from consecutive keys. The blob
//! holds the loop file and the slice starts; slicing runs where the loop is
//! loaded (the app or the control crate), decoding in factory creation, never
//! on the audio thread.

mod layout;
pub(super) use layout::layout;
mod config;
mod state;
#[cfg(test)]
mod tests;

use super::instrument::*;
use super::sample_kit::{Bank, BlobController, CUT_FADE_MS, Playhead, balance, load, same_default};
use super::sampler::sample::Sample;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    EventKind, NoteEvent, ParamDescriptor, ParamId, PluginError, ProcessBlock, ProcessSetup,
    Processor, ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use crate::ParamUnit::{Milliseconds, None as Unitless, Percent, Semitones};
use Scale::{Linear, Log, Steps, Toggle};
pub use config::MAX_SLICES;
use config::VOICES;
pub use state::SlicerLoop;

pub const SLICER_ID: &str = "openstudio.slicer";

const GLOBALS: [Param; 5] = [
    Param("Base Key (MIDI)", 0.0, 127.0, 60.0, Steps(Unitless)),
    Param("Attack", 0.5, 1_000.0, 1.0, Log(Milliseconds)),
    Param("Release", 1.0, 5_000.0, 40.0, Log(Milliseconds)),
    Param("Cut Itself", 0.0, 1.0, 1.0, Toggle),
    Param("Level", 0.0, 1.0, 0.85, Linear(Percent)),
];
const FIELDS: [Param; 4] = [
    Param("Pitch", -24.0, 24.0, 0.0, Linear(Semitones)),
    Param("Gain", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Reverse", 0.0, 1.0, 0.0, Toggle),
];
const BANK: Bank = Bank {
    globals: &GLOBALS,
    fields: &FIELDS,
    count: MAX_SLICES,
    group: "Slice",
    default_for: same_default,
};

/// Id of the base key parameter: the key that plays slice 1.
pub const SLICER_BASE_KEY: ParamId = ParamId(0);
const ATTACK: usize = 1;
const RELEASE: usize = 2;
const CUT: usize = 3;
const LEVEL: usize = 4;
const PITCH: usize = 0;
const GAIN: usize = 1;
const PAN: usize = 2;
const REVERSE: usize = 3;

/// The key that plays slice 1 for a slicer saved as `state`.
pub fn slicer_base_key(state: &ProcessorState) -> u8 {
    let value = state
        .param(SLICER_BASE_KEY)
        .unwrap_or(GLOBALS[SLICER_BASE_KEY.0 as usize].3);
    value.clamp(0.0, 127.0).round() as u8
}

pub(super) fn factory() -> impl ProcessorFactory {
    SlicerFactory(info(SLICER_ID, "Loop Slicer"))
}

struct SlicerFactory(ProcessorInfo);

impl ProcessorFactory for SlicerFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let layout = if state.blob.0.is_empty() {
            None
        } else {
            Some(
                SlicerLoop::from_blob(&state.blob).ok_or_else(|| PluginError::InvalidState {
                    id: ProcessorId::new(SLICER_ID),
                    reason: "expected a loop slicer JSON blob".into(),
                })?,
            )
        };
        let audio = layout.as_ref().and_then(|layout| load(&layout.path));
        let params = BANK.descriptors();
        let mut processor = Slicer::new(audio, layout.as_ref(), params.clone());
        for param in &params {
            let value = state.param(param.id).unwrap_or(param.default);
            processor.set_param(param.id, value);
        }
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(BlobController {
                params,
                blob: state.blob.clone(),
            }),
        })
    }
}

#[derive(Default)]
struct SliceVoice {
    head: Playhead,
    gains: [f64; CHANNELS],
}

struct Slicer {
    audio: Option<Sample>,
    /// Source frame range of each slice.
    regions: Vec<(usize, usize)>,
    params: Vec<f64>,
    limits: Vec<ParamDescriptor>,
    rate: f64,
    voices: Voices<SliceVoice>,
}

impl Slicer {
    fn new(
        audio: Option<Sample>,
        layout: Option<&SlicerLoop>,
        limits: Vec<ParamDescriptor>,
    ) -> Self {
        let regions = match (&audio, layout) {
            (Some(audio), Some(layout)) => {
                // The decoder keeps the file's rate, so this scale is 1 unless
                // the file changed since it was sliced.
                let scale = audio.rate / f64::from(layout.sample_rate);
                let length = audio.frames.len();
                let frame = |at: u64| ((at as f64 * scale).round() as usize).min(length);
                (0..layout.starts.len())
                    .map(|index| (frame(layout.starts[index]), frame(layout.slice_end(index))))
                    .filter(|(first, end)| end > first)
                    .collect()
            }
            _ => Vec::new(),
        };
        Self {
            audio,
            regions,
            params: limits.iter().map(|param| param.default).collect(),
            limits,
            rate: DEFAULT_RATE,
            voices: Voices::default(),
        }
    }

    fn field(&self, slice: usize, field: usize) -> f64 {
        self.params[BANK.id(slice, field)]
    }

    fn note_on(&mut self, note: NoteEvent) {
        let Some(audio) = &self.audio else { return };
        let base = self.params[SLICER_BASE_KEY.0 as usize] as i32;
        let Ok(slice) = usize::try_from(i32::from(note.key) - base) else {
            return;
        };
        let Some(&(first, end)) = self.regions.get(slice) else {
            return;
        };
        if self.params[CUT] > 0.0 {
            let fade = CUT_FADE_MS * 0.001 * self.rate;
            for slot in &mut self.voices.slots {
                slot.data.head.cut(fade);
            }
        }
        let direction = if self.field(slice, REVERSE) > 0.0 {
            -1.0
        } else {
            1.0
        };
        let step = direction * audio.rate / self.rate * ratio(self.field(slice, PITCH));
        let gain = self.field(slice, GAIN) * f64::from(note.velocity.clamp(0.0, 1.0));
        let [left, right] = balance(self.field(slice, PAN));
        let slot = self.voices.start(note, VOICES);
        slot.data = SliceVoice {
            head: Playhead::start(first, end, step),
            gains: [left * gain, right * gain],
        };
    }
}

impl Segmented for Slicer {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.voices.release(Some(note)),
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::PitchBend { .. } => {}
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let Some(audio) = &self.audio else { return };
        let amp = Adsr::new(
            [self.params[ATTACK], 1.0, 1.0, self.params[RELEASE]],
            self.rate,
        );
        let level = self.params[LEVEL];
        for slot in &mut self.voices.slots {
            if slot.note.is_none() {
                continue;
            }
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if !slot.amp.active() {
                    break;
                }
                let Some(frame) = slot.data.head.read(audio) else {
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

impl Processor for Slicer {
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
