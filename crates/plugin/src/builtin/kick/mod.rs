//! Tuned bass drum with an exponential pitch sweep and a short noise transient.

mod layout;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};
pub(super) use layout::layout;

use crate::ParamUnit::{Milliseconds, Percent, Semitones};
use Scale::{Linear, Log};

pub const KICK_ID: &str = "openstudio.kick";

const SPECS: [Param; 6] = [
    Param("Pitch Sweep", 0.0, 60.0, 28.0, Linear(Semitones)),
    Param("Sweep Time", 3.0, 300.0, 38.0, Log(Milliseconds)),
    Param("Decay", 40.0, 4_000.0, 680.0, Log(Milliseconds)),
    Param("Click", 0.0, 1.0, 0.18, Linear(Percent)),
    Param("Distortion", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.8, Linear(Percent)),
];

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(KICK_ID, "Bass Drum"),
        params: || descriptors(&SPECS),
        build: || {
            Box::new(Kick {
                rate: DEFAULT_RATE,
                params: defaults(&SPECS),
                voice: KickVoice::default(),
            })
        },
    }
}

#[derive(Clone, Copy)]
pub(super) struct KickTone {
    sweep: f64,
    pitch_decay: f64,
    amp_decay: f64,
    click_decay: f64,
    attack: f64,
    click: f64,
    distortion: f64,
    level: f64,
}

impl KickTone {
    pub(super) fn new(
        [sweep, sweep_ms, decay_ms, click, distortion, level]: [f64; 6],
        rate: f64,
    ) -> Self {
        Self {
            sweep,
            pitch_decay: decay(sweep_ms * 4.0, rate),
            amp_decay: decay(decay_ms, rate),
            click_decay: decay(9.0, rate),
            attack: 1.0 / (0.001 * rate).max(1.0),
            click,
            distortion,
            level,
        }
    }
}

#[derive(Default)]
pub(super) struct KickVoice {
    phase: f64,
    base_step: f64,
    velocity: f64,
    body: f64,
    pitch_env: f64,
    click_env: f64,
    attack: f64,
    noise: Noise,
    previous_noise: f64,
}

impl KickVoice {
    /// Starts a hit at `key`, detuned by `fine_pitch` cents.
    pub(super) fn start(&mut self, key: u8, velocity: f32, fine_pitch: f32, rate: f64) {
        *self = Self {
            base_step: hz(f64::from(key)) * cents_ratio(fine_pitch) / rate,
            velocity: f64::from(velocity.clamp(0.0, 1.0)),
            body: 1.0,
            pitch_env: 1.0,
            click_env: 1.0,
            noise: Noise::seeded(u32::from(key)),
            ..Self::default()
        };
    }

    pub(super) fn next(&mut self, tone: KickTone) -> f64 {
        if self.body < 1e-5 {
            return 0.0;
        }
        self.attack = (self.attack + tone.attack).min(1.0);
        let body = sine(self.phase) * self.body;
        let noise = self.noise.next();
        let click = (noise - self.previous_noise) * 0.5 * self.click_env * tone.click;
        self.previous_noise = noise;
        let step = (self.base_step * ratio(tone.sweep * self.pitch_env)).min(0.45);
        self.phase = (self.phase + step).fract();
        self.pitch_env *= tone.pitch_decay;
        self.body *= tone.amp_decay;
        self.click_env *= tone.click_decay;
        let drive = 1.0 + 7.0 * tone.distortion;
        ((body + click) * drive).tanh() * self.attack * self.velocity * tone.level
    }
}

struct Kick {
    rate: f64,
    params: [f64; SPECS.len()],
    voice: KickVoice,
}

impl Segmented for Kick {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => {
                self.voice
                    .start(note.key, note.velocity, note.fine_pitch, self.rate)
            }
            // Pitch is set per hit, so a bend does not change a sounding drum.
            EventKind::NoteOff(_) | EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
            EventKind::AllNotesOff => self.reset(),
            EventKind::Param { id, value } => self.set_param(id, value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let tone = KickTone::new(self.params, self.rate);
        for (left, right) in left.iter_mut().zip(right) {
            *left = self.voice.next(tone) as f32;
            *right = *left;
        }
    }
}

impl Processor for Kick {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voice = KickVoice::default();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
