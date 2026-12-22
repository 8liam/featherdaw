//! Polyphonic sample player. The blob stores a UTF-8 file path, or a `pack:/`
//! reference to a bundled sample. An empty blob plays the bundled A3 lead. File
//! access and decoding finish in factory creation, on the UI thread, never on
//! the audio thread.

mod layout;

pub(super) use layout::layout;
pub(super) mod sample;

use super::factory::apply_params;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    Controller, EventKind, ParamDescriptor, ParamId, PluginError, ProcessBlock, ProcessSetup,
    Processor, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState, StateBlob,
};

use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use Scale::{Choice, Linear, Log, Steps, Toggle};
use sample::Sample;
pub(super) use sample::decode_file;
pub use sample::{sample_blob, sample_file, sample_name};

pub const SAMPLER_ID: &str = "openstudio.sampler";

const SPECS: [Param; 15] = [
    Param("Root Key (MIDI)", 0.0, 127.0, 57.0, Steps(Unitless)),
    Param("Attack", 0.5, 5_000.0, 3.0, Log(Milliseconds)),
    Param("Decay", 1.0, 5_000.0, 320.0, Log(Milliseconds)),
    Param("Sustain", 0.0, 1.0, 0.9, Linear(Percent)),
    Param("Release", 1.0, 10_000.0, 95.0, Log(Milliseconds)),
    Param(
        "Filter Type",
        0.0,
        3.0,
        0.0,
        Choice(&["Off", "Low Pass", "High Pass", "Band Pass"]),
    ),
    Param("Cutoff", 20.0, 20_000.0, 8_000.0, Log(Hertz)),
    Param("Resonance", 0.0, 1.0, 0.17, Linear(Percent)),
    Param("Start Offset", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Loop", 0.0, 1.0, 0.0, Toggle),
    Param("Reverse", 0.0, 1.0, 0.0, Toggle),
    Param("Bend Range", 0.0, 48.0, 2.0, Steps(Semitones)),
    Param("Pitch Bend", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Polyphony", 1.0, 16.0, 12.0, Steps(Unitless)),
    Param("Level", 0.0, 1.0, 0.85, Linear(Percent)),
];

const OFFSET: usize = 8;
const REVERSE: usize = 10;
const POLYPHONY: usize = 13;

pub(super) fn factory() -> impl ProcessorFactory {
    SamplerFactory(info(SAMPLER_ID, "Sampler"))
}

struct SamplerFactory(ProcessorInfo);

impl ProcessorFactory for SamplerFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let sample = Sample::load(&state.blob)?;
        let overview = Some(sample.overview(OVERVIEW_COLUMNS));
        let mut processor = Sampler {
            sample,
            params: defaults(&SPECS),
            rate: DEFAULT_RATE,
            voices: Voices::default(),
            bend: 0.0,
        };
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(SampleController {
                params,
                blob: state.blob.clone(),
                overview,
            }),
        })
    }
}

/// Parameters plus the blob naming the sample, which a saved project keeps.
pub(super) struct SampleController {
    pub(super) params: Vec<ParamDescriptor>,
    pub(super) blob: StateBlob,
    /// Peaks of the loaded sample for the editor's display.
    pub(super) overview: Option<std::sync::Arc<[f32]>>,
}

/// Columns in a sample overview.
pub(super) const OVERVIEW_COLUMNS: usize = 256;

impl Controller for SampleController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn sample_overview(&self) -> Option<std::sync::Arc<[f32]>> {
        self.overview.clone()
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }
}

#[derive(Default)]
struct Voice {
    position: f64,
    first: usize,
    end: usize,
    filters: [FilterState; CHANNELS],
}

impl Voice {
    fn start(&mut self, length: usize, offset: f64, reverse: bool) {
        let last = length - 1;
        let skipped = (offset * last as f64).round() as usize;
        if reverse {
            self.end = length - skipped;
            self.position = (self.end - 1) as f64;
        } else {
            self.first = skipped;
            self.end = length;
            self.position = self.first as f64;
        }
    }

    fn read(&mut self, sample: &Sample, looping: bool, step: f64) -> Option<[f64; CHANNELS]> {
        if self.position < self.first as f64 || self.position >= self.end as f64 {
            if !looping {
                return None;
            }
            let first = self.first as f64;
            self.position =
                first + (self.position - first).rem_euclid((self.end - self.first) as f64);
            // Floating-point rounding can place the wrapped value at the exclusive end.
            if self.position >= self.end as f64 {
                self.position = first;
            }
        }
        let index = self.position as usize;
        let fraction = self.position.fract();
        let next = if index + 1 < self.end {
            index + 1
        } else if looping {
            self.first
        } else {
            index
        };
        self.position += step;
        Some(std::array::from_fn(|ch| {
            let a = f64::from(sample.frames[index][ch]);
            let b = f64::from(sample.frames[next][ch]);
            a + (b - a) * fraction
        }))
    }
}

struct Sampler {
    sample: Sample,
    rate: f64,
    params: [f64; SPECS.len()],
    voices: Voices<Voice>,
    /// Live pitch bend, -1.0 to 1.0, added to the Pitch Bend parameter.
    bend: f64,
}

impl Segmented for Sampler {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => {
                let slot = self.voices.start(note, self.params[POLYPHONY] as usize);
                slot.data.start(
                    self.sample.frames.len(),
                    self.params[OFFSET],
                    self.params[REVERSE] > 0.0,
                );
            }
            EventKind::NoteOff(note) => self.voices.release(Some(note)),
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = f64::from(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let [
            root,
            attack,
            decay,
            sustain,
            release,
            mode,
            cutoff,
            resonance,
            _,
            looping,
            reverse,
            range,
            bend,
            _,
            gain,
        ] = self.params;
        let amp = Adsr::new([attack, decay, sustain, release], self.rate);
        let filter = Filter::new(cutoff, 2.0 - resonance * 1.83, self.rate);
        let direction = if reverse > 0.0 { -1.0 } else { 1.0 };
        let source_step = direction * self.sample.rate / self.rate;
        let bend = (bend + self.bend).clamp(-1.0, 1.0);
        left.fill(0.0);
        right.fill(0.0);
        for slot in &mut self.voices.slots {
            let Some(note) = slot.note else { continue };
            let step = source_step * ratio(note.pitch() - root + range * bend);
            let gain = gain * f64::from(note.velocity.clamp(0.0, 1.0));
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if !slot.amp.active() {
                    break;
                }
                let Some(mut frame) = slot.data.read(&self.sample, looping > 0.0, step) else {
                    slot.amp = Envelope::default();
                    break;
                };
                if mode > 0.0 {
                    for (sample, state) in frame.iter_mut().zip(&mut slot.data.filters) {
                        *sample = state.next(*sample, filter, mode as usize - 1);
                    }
                }
                let level = slot.amp.next(amp) * gain;
                *left += (frame[0] * level) as f32;
                *right += (frame[1] * level) as f32;
            }
        }
        for sample in left.iter_mut().chain(right) {
            *sample = output(f64::from(*sample));
        }
    }
}

impl Processor for Sampler {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
        self.bend = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
        if id.0 as usize == POLYPHONY {
            for slot in &mut self.voices.slots[self.params[POLYPHONY] as usize..] {
                slot.amp.release();
            }
        }
    }
}
