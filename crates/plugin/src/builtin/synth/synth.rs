//! The synth processor.

use studio_utils::gain::db_to_linear;

use super::config::*;
use super::params::params;
use super::voice::{EnvelopeTimes, FilterCoefficients, Voice, WAVES, Wave};
use crate::builtin::dsp::{SmoothedParam, control_block};
use crate::builtin::factory::BuiltinFactory;
use crate::builtin::instrument::{bend_ratio, matches_note, ratio};
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::param::ParamId;
use crate::processor::{EventKind, NoteEvent, NoteGlide, ProcessBlock, ProcessSetup, Processor};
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
    resonance: f64,
}

pub(super) struct Synth {
    sample_rate: f64,
    settings: Settings,
    times: EnvelopeTimes,
    filter: FilterCoefficients,
    /// Cutoff in hertz, ramped so sweeps do not step.
    cutoff: SmoothedParam,
    gain: SmoothedParam,
    voices: [Voice; VOICES],
    started: u64,
    /// Pitch bend as a frequency ratio.
    bend: f64,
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
                resonance: RESONANCE_DEFAULT,
            },
            times: EnvelopeTimes::default(),
            filter: FilterCoefficients::default(),
            cutoff: SmoothedParam::new(CUTOFF_DEFAULT as f32),
            gain: SmoothedParam::new(db_to_linear(GAIN_DEFAULT as f32)),
            voices: [Voice::default(); VOICES],
            started: 0,
            bend: 1.0,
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
        self.update_filter(self.cutoff.current());
    }

    /// Recomputes the filter for `cutoff` hertz and the current resonance.
    fn update_filter(&mut self, cutoff: f32) {
        self.filter = self.filter_at(f64::from(cutoff));
    }

    fn filter_at(&self, cutoff: f64) -> FilterCoefficients {
        let cutoff = cutoff.min(self.sample_rate * MAX_CUTOFF_RATIO);
        let damping = DAMPING_MIN_RESONANCE
            + (DAMPING_MAX_RESONANCE - DAMPING_MIN_RESONANCE) * self.settings.resonance;
        FilterCoefficients::new(cutoff, damping, self.sample_rate)
    }

    fn note_on(&mut self, note: NoteEvent) {
        // A slide bends the newest sounding voice instead of starting one.
        if let NoteGlide::Slide { frames } = note.glide
            && let Some(voice) = self
                .voices
                .iter_mut()
                .filter(|voice| !voice.is_released())
                .max_by_key(|voice| voice.age)
        {
            voice.slide(note.pitch(), frames, self.sample_rate);
            return;
        }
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
        self.voices[slot].start(note, self.started, self.sample_rate);
    }
}

impl Segmented for Synth {
    fn event(&mut self, kind: &EventKind) {
        match *kind {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => {
                let times = self.times;
                for voice in &mut self.voices {
                    if voice.note.is_some_and(|start| matches_note(start, note)) {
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
            EventKind::NoteExpression(event) => {
                for voice in &mut self.voices {
                    if !voice.is_released() && voice.note.is_some_and(|note| event.is_for(&note)) {
                        voice.expression.apply(&event);
                    }
                }
            }
            EventKind::PitchBend { value, .. } => self.bend = bend_ratio(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]) {
        let [left, right] = outputs;
        left.fill(0.0);
        let (wave, times, bend) = (self.settings.wave, self.times, self.bend);
        let mut start = 0;
        while start < left.len() {
            let ramping = self.cutoff.is_ramping();
            let len = control_block(left.len() - start, ramping);
            let mut cutoff = self.cutoff.current();
            if ramping {
                cutoff = self.cutoff.peek(len - 1);
                self.update_filter(cutoff);
                self.cutoff.advance(len);
            }
            let chunk = &mut left[start..start + len];
            let filter = self.filter;
            for index in 0..self.voices.len() {
                let brightness = self.voices[index].expression.brightness();
                let filter = if brightness == 0.0 {
                    filter
                } else {
                    self.filter_at(f64::from(cutoff) * ratio(brightness))
                };
                self.voices[index].render(chunk, wave, &times, &filter, bend);
            }
            start += len;
        }
        for (frame, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            *left *= self.gain.peek(frame);
            *right = *left;
        }
        self.gain.advance(left.len());
    }
}

impl Processor for Synth {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.sample_rate = f64::from(setup.sample_rate.max(1));
        for param in [&mut self.cutoff, &mut self.gain] {
            param.set_rate(self.sample_rate);
            param.snap();
        }
        self.update();
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(Voice::silence);
        self.bend = 1.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        // NaN passes every clamp below and would poison the voices.
        if value.is_nan() {
            return;
        }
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
            CUTOFF => {
                self.cutoff.set(value as f32);
                return;
            }
            RESONANCE => settings.resonance = value.clamp(0.0, 1.0),
            GAIN => {
                self.gain.set(db_to_linear(value as f32));
                return;
            }
            _ => return,
        }
        self.update();
    }
}
