//! Grain Cloud: a granular sampler. Each held note sprays short windowed
//! grains read from the loaded sample around a scan position, with random
//! position, timing, pitch, direction and pan. The blob names the sample as
//! the Sampler's does; file access and decoding finish in factory creation.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;

pub use config::GRAIN_ID;
pub(super) use config::WINDOW_LABELS;
pub(super) use layout::layout;

use std::f64::consts::{FRAC_PI_4, PI, SQRT_2};

use super::factory::apply_params;
use super::instrument::*;
use super::sampler::sample::Sample;
use super::sampler::{OVERVIEW_COLUMNS, SampleController};
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{
    EventKind, NoteEvent, ParamId, PluginError, ProcessBlock, ProcessSetup, Processor,
    ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
};
use config::*;
use params::*;

pub(super) fn factory() -> impl ProcessorFactory {
    GrainFactory(info(GRAIN_ID, NAME))
}

struct GrainFactory(ProcessorInfo);

impl ProcessorFactory for GrainFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = descriptors(&SPECS);
        let sample = Sample::load(&state.blob)?;
        let overview = Some(sample.overview(OVERVIEW_COLUMNS));
        let mut processor = GrainCloud::new(sample);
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

#[derive(Clone, Copy, Default)]
struct Cloud {
    note: Option<NoteEvent>,
    envelope: Envelope,
    age: u64,
    /// Frames until the next grain.
    timer: f64,
    /// Scan offset as a fraction of the sample.
    scan: f64,
    velocity: f64,
    /// This frame's envelope level.
    level: f64,
}

#[derive(Clone, Copy, Default)]
struct Grain {
    active: bool,
    cloud: usize,
    /// Read position in sample frames.
    position: f64,
    /// Sample frames per output frame; negative plays backwards.
    step: f64,
    age: f64,
    length: f64,
    gains: [f64; CHANNELS],
}

struct GrainCloud {
    rate: f64,
    params: [f64; PARAM_COUNT],
    sample: Sample,
    clouds: [Cloud; VOICES],
    grains: [Grain; GRAINS],
    age: u64,
    noise: Noise,
    /// Pitch bend in semitones.
    bend: f64,
}

/// The window's level at `x`, 0 to 1 across the grain. Grain Haze shares it.
pub(super) fn window(shape: usize, x: f64) -> f64 {
    match shape {
        1 => 1.0 - (2.0 * x - 1.0).abs(),
        2 => (x / TRAPEZOID_EDGE)
            .min((1.0 - x) / TRAPEZOID_EDGE)
            .min(1.0),
        3 => (-0.5 * ((x - 0.5) / GAUSS_WIDTH).powi(2)).exp(),
        _ => 0.5 - 0.5 * (2.0 * PI * x).cos(),
    }
    .max(0.0)
}

impl GrainCloud {
    fn new(sample: Sample) -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            sample,
            clouds: [Cloud::default(); VOICES],
            grains: [Grain::default(); GRAINS],
            age: 0,
            noise: Noise::default(),
            bend: 0.0,
        }
    }

    fn start(&mut self, note: NoteEvent) {
        let limit = (self.params[POLYPHONY] as usize).clamp(1, VOICES);
        let index = self.clouds[..limit]
            .iter()
            .enumerate()
            .min_by_key(|(_, cloud)| {
                (
                    cloud.envelope.active(),
                    !cloud.envelope.released(),
                    cloud.age,
                )
            })
            .map_or(0, |(index, _)| index);
        self.age = self.age.saturating_add(1);
        for grain in &mut self.grains {
            if grain.cloud == index {
                grain.active = false;
            }
        }
        let mut envelope = Envelope::default();
        envelope.trigger();
        self.clouds[index] = Cloud {
            note: Some(note),
            envelope,
            age: self.age,
            velocity: f64::from(note.velocity.clamp(0.0, 1.0)),
            ..Cloud::default()
        };
    }

    fn release(&mut self, note: Option<NoteEvent>) {
        for cloud in &mut self.clouds {
            if note.is_none_or(|end| cloud.note.is_some_and(|start| matches_note(start, end))) {
                cloud.envelope.release();
            }
        }
    }

    /// Starts a grain for `cloud`, unless every grain is busy.
    fn spawn(&mut self, cloud: usize, length: f64) {
        let Some(slot) = self.grains.iter().position(|grain| !grain.active) else {
            return;
        };
        let Some(note) = self.clouds[cloud].note else {
            return;
        };
        let frames = self.sample.frames.len() as f64;
        let jitter = self.noise.next() * 0.5 * self.params[SPREAD];
        let at = (self.params[POSITION] + self.clouds[cloud].scan + jitter).rem_euclid(1.0);
        let semitones = note.pitch() - self.params[ROOT]
            + self.params[PITCH]
            + self.bend
            + self.noise.next() * self.params[PITCH_SPREAD];
        let mut step = ratio(semitones) * self.sample.rate / self.rate;
        if 0.5 + 0.5 * self.noise.next() < self.params[REVERSE] {
            step = -step;
        }
        let pan = self.noise.next() * self.params[STEREO] * PAN_RANGE;
        let angle = (pan + 1.0) * FRAC_PI_4;
        self.grains[slot] = Grain {
            active: true,
            cloud,
            position: at * (frames - 1.0),
            step,
            age: 0.0,
            length,
            gains: [angle.cos() * SQRT_2, angle.sin() * SQRT_2],
        };
    }

    fn read(&self, position: f64) -> [f64; CHANNELS] {
        let frames = &self.sample.frames;
        let len = frames.len();
        let position = position.rem_euclid(len as f64);
        let index = (position as usize).min(len - 1);
        let next = (index + 1) % len;
        let fraction = position - index as f64;
        std::array::from_fn(|channel| {
            let a = f64::from(frames[index][channel]);
            let b = f64::from(frames[next][channel]);
            a + (b - a) * fraction
        })
    }
}

impl Segmented for GrainCloud {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.start(note),
            EventKind::NoteOff(note) => self.release(Some(note)),
            EventKind::AllNotesOff => self.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let adsr = Adsr::new(
            [0, 1, 2, 3].map(|offset| self.params[ATTACK + offset]),
            self.rate,
        );
        let length = (self.params[SIZE] * 0.001 * self.rate).max(2.0);
        let interval = self.rate / self.params[DENSITY];
        let overlap = (self.params[DENSITY] * self.params[SIZE] * 0.001).max(1.0);
        let gain = self.params[LEVEL] / overlap.sqrt();
        let spray = self.params[SPRAY];
        let scan_step =
            self.params[SCAN] * self.sample.rate / self.rate / self.sample.frames.len() as f64;
        let shape = self.params[WINDOW] as usize;
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            for index in 0..VOICES {
                if self.clouds[index].note.is_none() {
                    continue;
                }
                let cloud = &mut self.clouds[index];
                cloud.level = cloud.envelope.next(adsr) * cloud.velocity;
                if !cloud.envelope.active() {
                    cloud.note = None;
                    continue;
                }
                cloud.scan = (cloud.scan + scan_step).rem_euclid(1.0);
                cloud.timer -= 1.0;
                if cloud.timer <= 0.0 && !cloud.envelope.released() {
                    let jitter = 1.0 + spray * self.noise.next();
                    self.clouds[index].timer += interval * jitter.max(0.05);
                    self.spawn(index, length);
                }
            }
            let mut mix = [0.0; CHANNELS];
            for index in 0..GRAINS {
                let grain = self.grains[index];
                if !grain.active {
                    continue;
                }
                let cloud = &self.clouds[grain.cloud];
                if cloud.note.is_none() {
                    self.grains[index].active = false;
                    continue;
                }
                let level = window(shape, grain.age / grain.length) * cloud.level * gain;
                let frame = self.read(grain.position);
                for channel in 0..CHANNELS {
                    mix[channel] += frame[channel] * level * grain.gains[channel];
                }
                let grain = &mut self.grains[index];
                grain.age += 1.0;
                grain.position += grain.step;
                if grain.age >= grain.length {
                    grain.active = false;
                }
            }
            *left = output(mix[0]);
            *right = output(mix[1]);
        }
    }
}

impl Processor for GrainCloud {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.clouds = [Cloud::default(); VOICES];
        self.grains = [Grain::default(); GRAINS];
        self.bend = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}

#[cfg(test)]
impl GrainCloud {
    /// A cloud over an in-memory sample, as a playable instance.
    fn instance(sample: Sample) -> ProcessorInstance {
        let params = descriptors(&SPECS);
        let overview = Some(sample.overview(OVERVIEW_COLUMNS));
        let mut processor = Self::new(sample);
        processor.prepare(&ProcessSetup {
            sample_rate: super::probe::RATE,
            max_block_frames: super::probe::BLOCK,
        });
        ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(SampleController {
                params,
                blob: crate::StateBlob::default(),
                overview,
            }),
        }
    }
}
