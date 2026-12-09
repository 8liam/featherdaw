//! The synth processor.

use studio_utils::gain::db_to_linear;

use super::config::*;
use super::params::params;
use super::voice::{EnvelopeTimes, FilterCoefficients, Voice, WAVES, Wave};
use crate::builtin::factory::BuiltinFactory;
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::param::ParamId;
use crate::processor::{EventKind, ProcessBlock, ProcessSetup, Processor};
use crate::registry::{ProcessorInfo, ProcessorKind};
use crate::state::ProcessorId;

/// Registry entry of the synth.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(SYNTH_ID),
            name: NAME.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Instrument,
        },
        params,
        build: || Box::new(Synth::new()),
    }
}

/// Parameter values in their plain units.
#[derive(Debug, Clone, Copy)]
struct Settings {
    wave: Wave,
    attack_ms: f64,
    decay_ms: f64,
    sustain: f64,
    release_ms: f64,
    cutoff: f64,
    resonance: f64,
    gain: f32,
}

pub(super) struct Synth {
    sample_rate: f64,
    settings: Settings,
    times: EnvelopeTimes,
    filter: FilterCoefficients,
    voices: [Voice; VOICES],
    started: u64,
}

impl Synth {
    pub(super) fn new() -> Self {
        let mut synth = Self {
            sample_rate: f64::from(DEFAULT_RATE),
            settings: Settings {
                wave: Wave::Saw,
                attack_ms: ATTACK_DEFAULT,
                decay_ms: DECAY_DEFAULT,
                sustain: SUSTAIN_DEFAULT,
                release_ms: RELEASE_DEFAULT,
                cutoff: CUTOFF_DEFAULT,
                resonance: RESONANCE_DEFAULT,
                gain: db_to_linear(GAIN_DEFAULT as f32),
            },
            times: EnvelopeTimes::default(),
            filter: FilterCoefficients::default(),
            voices: [Voice::default(); VOICES],
            started: 0,
        };
        synth.update();
        synth
    }

    /// Recomputes what depends on the settings and the sample rate.
    fn update(&mut self) {
        let frames = |ms: f64| (ms / MS_PER_SECOND * self.sample_rate).max(MIN_SEGMENT_FRAMES);
        let settings = self.settings;
        self.times = EnvelopeTimes {
            attack: frames(settings.attack_ms),
            decay: frames(settings.decay_ms),
            sustain: settings.sustain,
            release: frames(settings.release_ms),
        };
        let cutoff = settings.cutoff.min(self.sample_rate * MAX_CUTOFF_RATIO);
        let damping = DAMPING_MIN_RESONANCE
            + (DAMPING_MAX_RESONANCE - DAMPING_MIN_RESONANCE) * settings.resonance;
        self.filter = FilterCoefficients::new(cutoff, damping, self.sample_rate);
    }

    fn note_on(&mut self, key: u8, velocity: f32) {
        self.started += 1;
        let free = self.voices.iter().position(Voice::is_idle);
        let slot = free.unwrap_or_else(|| {
            // Steal the oldest released voice, then the oldest.
            let mut oldest = 0;
            for (index, voice) in self.voices.iter().enumerate() {
                let best = &self.voices[oldest];
                if (!voice.is_released(), voice.age) < (!best.is_released(), best.age) {
                    oldest = index;
                }
            }
            oldest
        });
        self.voices[slot].start(key, velocity, self.started, self.sample_rate);
    }
}

impl Segmented for Synth {
    fn event(&mut self, kind: &EventKind) {
        match *kind {
            EventKind::NoteOn(note) => self.note_on(note.key, note.velocity),
            EventKind::NoteOff(note) => {
                let times = self.times;
                for voice in &mut self.voices {
                    if voice.key == note.key {
                        voice.release(&times);
                    }
                }
            }
            EventKind::AllNotesOff => {
                let times = self.times;
                self.voices
                    .iter_mut()
                    .for_each(|voice| voice.release(&times));
            }
            EventKind::Param { id, value } => self.set_param(id, value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]) {
        let [left, right] = outputs;
        left.fill(0.0);
        let (wave, times, filter) = (self.settings.wave, self.times, self.filter);
        for voice in &mut self.voices {
            voice.render(left, wave, &times, &filter);
        }
        let gain = self.settings.gain;
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            *left *= gain;
            *right = *left;
        }
    }
}

impl Processor for Synth {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.sample_rate = f64::from(setup.sample_rate.max(1));
        self.update();
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(Voice::silence);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let settings = &mut self.settings;
        match id.0 {
            WAVE => {
                let index = value.round().max(0.0) as usize;
                settings.wave = WAVES.get(index).copied().unwrap_or_default();
            }
            ATTACK => settings.attack_ms = value,
            DECAY => settings.decay_ms = value,
            SUSTAIN => settings.sustain = value.clamp(0.0, 1.0),
            RELEASE => settings.release_ms = value,
            CUTOFF => settings.cutoff = value,
            RESONANCE => settings.resonance = value.clamp(0.0, 1.0),
            GAIN => settings.gain = db_to_linear(value as f32),
            _ => return,
        }
        self.update();
    }
}
