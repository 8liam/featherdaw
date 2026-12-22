//! One-shot synth kit. GM drum keys work alongside a compact C4–B4 keyboard layout.

mod layout;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::kick::{KickTone, KickVoice};
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};
pub(super) use layout::layout;

use crate::ParamUnit::Percent;
use Scale::Linear;

pub const DRUMS_ID: &str = "openstudio.drums";

/// General MIDI drum keys Drum Synth plays: kick.
pub const GM_KICK: u8 = 36;
/// Side stick, Drum Synth's rim.
pub const GM_RIM: u8 = 37;
/// Acoustic snare.
pub const GM_SNARE: u8 = 38;
/// Hand clap.
pub const GM_CLAP: u8 = 39;
/// Closed hi-hat.
pub const GM_CLOSED_HAT: u8 = 42;
/// Open hi-hat.
pub const GM_OPEN_HAT: u8 = 46;

const SPECS: [Param; 4] = [
    Param("Tone", 0.0, 1.0, 0.55, Linear(Percent)),
    Param("Decay", 0.25, 2.5, 1.0, Linear(Percent)),
    Param("Stereo Width", 0.0, 1.0, 0.65, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.88, Linear(Percent)),
];

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(DRUMS_ID, "Drum Synth"),
        params: || descriptors(&SPECS),
        build: || {
            Box::new(Drums {
                rate: DEFAULT_RATE,
                params: defaults(&SPECS),
                kick: KickVoice::default(),
                hits: [Hit::default(); 9],
            })
        },
    }
}

#[derive(Clone, Copy)]
enum Drum {
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    LowTom,
    MidTom,
    HighTom,
    Rim,
    PedalHat,
}

const DRUMS: [Drum; 9] = [
    Drum::Snare,
    Drum::Clap,
    Drum::ClosedHat,
    Drum::OpenHat,
    Drum::LowTom,
    Drum::MidTom,
    Drum::HighTom,
    Drum::Rim,
    Drum::PedalHat,
];

impl Drum {
    fn duration(self) -> f64 {
        match self {
            Self::Snare => 270.0,
            Self::Clap => 320.0,
            Self::ClosedHat => 90.0,
            Self::OpenHat => 900.0,
            Self::LowTom | Self::MidTom | Self::HighTom => 440.0,
            Self::Rim => 85.0,
            Self::PedalHat => 135.0,
        }
    }

    fn frequency(self) -> f64 {
        match self {
            Self::Snare => 183.0,
            Self::LowTom => 89.0,
            Self::MidTom => 123.0,
            Self::HighTom => 169.0,
            Self::Rim => 540.0,
            _ => 0.0,
        }
    }

    fn pan(self) -> f64 {
        match self {
            Self::ClosedHat | Self::PedalHat | Self::HighTom => -0.35,
            Self::LowTom | Self::OpenHat => 0.45,
            Self::Clap | Self::Rim => 0.22,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Hit {
    phase: f64,
    phase2: f64,
    time: f64,
    body: f64,
    velocity: f64,
    pitch_env: f64,
    /// The hit's fine pitch as a frequency ratio.
    detune: f64,
    noise: Noise,
    filter: FilterState,
}

struct Tone {
    rate: f64,
    fall: f64,
    sweep: f64,
    color: f64,
    noise_filter: Filter,
}

impl Hit {
    fn start(&mut self, key: u8, velocity: f32, fine_pitch: f32) {
        *self = Self {
            body: 1.0,
            velocity: f64::from(velocity.clamp(0.0, 1.0)),
            pitch_env: 1.0,
            detune: cents_ratio(fine_pitch),
            noise: Noise::seeded(u32::from(key)),
            ..Self::default()
        };
    }

    fn next(&mut self, drum: Drum, tone: &Tone) -> f64 {
        let time = self.time;
        self.time += 1.0 / tone.rate;
        let band = self.filter.next(self.noise.next(), tone.noise_filter, 2);
        let body = sine(self.phase);
        let overtone = sine(self.phase2);
        let frequency = drum.frequency() * self.detune;
        let step = (frequency * (1.0 + 0.6 * self.pitch_env) / tone.rate).min(0.45);
        self.phase = (self.phase + step).fract();
        self.phase2 = (self.phase2 + (step * 1.63).min(0.45)).fract();
        self.pitch_env *= tone.sweep;
        let signal = match drum {
            Drum::Snare => body * self.pitch_env * 0.48 + band * (0.6 + tone.color * 0.6),
            Drum::Clap => {
                // Three early bursts are followed by a softer diffuse tail.
                let burst = if time < 0.033 {
                    (1.0 - (time / 0.011).fract()).powi(3)
                } else {
                    0.0
                };
                band * (0.55 + 1.35 * burst)
            }
            Drum::ClosedHat | Drum::OpenHat | Drum::PedalHat => band * 0.9,
            Drum::LowTom | Drum::MidTom | Drum::HighTom => {
                body * 0.58 + overtone * self.pitch_env * 0.21 + band * 0.1
            }
            Drum::Rim => (body + 0.52 * overtone) * 0.43 + band * 0.26,
        };
        let sample = signal * self.body * self.velocity * (time * 2_000.0).min(1.0);
        self.body *= tone.fall;
        sample
    }
}

struct Drums {
    rate: f64,
    params: [f64; SPECS.len()],
    kick: KickVoice,
    hits: [Hit; DRUMS.len()],
}

impl Drums {
    /// Plays the drum mapped to the note's key. Fine pitch detunes the
    /// tonal drums; the hats are noise and stay put.
    fn hit(&mut self, note: NoteEvent) {
        let NoteEvent {
            key,
            velocity,
            fine_pitch,
            ..
        } = note;
        let drum = match key {
            35 | GM_KICK | 60 => {
                self.kick.start(GM_KICK, velocity, fine_pitch, self.rate);
                return;
            }
            GM_SNARE | 40 | 62 | 69 => Drum::Snare,
            GM_CLAP | 63 => Drum::Clap,
            GM_CLOSED_HAT | 66 => Drum::ClosedHat,
            GM_OPEN_HAT | 70 => Drum::OpenHat,
            41 | 43 | 64 => Drum::LowTom,
            45 | 47 | 65 => Drum::MidTom,
            48 | 50 | 67 => Drum::HighTom,
            GM_RIM | 61 => Drum::Rim,
            44 | 68 | 71 => Drum::PedalHat,
            _ => return,
        };
        if matches!(drum, Drum::ClosedHat | Drum::PedalHat) {
            self.hits[Drum::OpenHat as usize].body *= 0.05;
        }
        self.hits[drum as usize].start(key, velocity, fine_pitch);
    }
}

impl Segmented for Drums {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.hit(note),
            // Pitch is set per hit, so a bend does not change a sounding drum.
            EventKind::NoteOff(_) | EventKind::PitchBend { .. } | EventKind::NoteExpression(_) => {}
            EventKind::AllNotesOff => self.reset(),
            EventKind::Param { id, value } => self.set_param(id, value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let [color, length, width, gain] = self.params;
        let rate = self.rate;
        let kick = KickTone::new([24.0, 34.0, 320.0 * length, color * 0.3, 0.16, 0.75], rate);
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            let sample = self.kick.next(kick) as f32;
            *left = sample;
            *right = sample;
        }
        for (hit, drum) in self.hits.iter_mut().zip(DRUMS) {
            if hit.body < 1e-5 {
                continue;
            }
            let center = match drum {
                Drum::ClosedHat | Drum::OpenHat | Drum::PedalHat => 4_500.0 + 5_000.0 * color,
                Drum::Clap => 900.0 + 2_600.0 * color,
                _ => 800.0 + 4_000.0 * color,
            };
            let tone = Tone {
                rate,
                fall: decay(drum.duration() * length, rate),
                sweep: decay(145.0, rate),
                color,
                noise_filter: Filter::new(center, 0.85, rate),
            };
            let pan = drum.pan() * width;
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                let sample = hit.next(drum, &tone);
                *left += (sample * (1.0 - pan)) as f32;
                *right += (sample * (1.0 + pan)) as f32;
            }
        }
        for sample in left.iter_mut().chain(right) {
            *sample = output(f64::from(*sample) * gain);
        }
    }
}

impl Processor for Drums {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.kick = KickVoice::default();
        self.hits = [Hit::default(); DRUMS.len()];
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
