//! Rage presets for Prism: supersaw and detuned hyper leads, bright plucks,
//! distorted portamento leads, chords cut short for a trance gate, bell
//! leads, pitch-bend stabs and dark buzzy synths. Parameter codes are listed
//! at the top of `prism.rs`. Classic Morph at position 0.66 is a saw and at
//! 1.0 a square; Mod 1 is Env 2 to F1 Cutoff unless a preset moves it.

use super::factory::FactoryPreset;
use super::prism::prism;

pub(super) const PRISM_RAGE: &[FactoryPreset] = &[
    // Leads.
    prism(
        "Neon Riot Supersaw",
        &[
            ("A Unison", 9.0),
            ("A Detune", 0.4),
            ("A Detune Curve", 2.0),
            ("A Blend", 0.45),
            ("A Spread", 1.0),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 0.66),
            ("B Octave", 1.0),
            ("B Unison", 5.0),
            ("B Detune", 0.3),
            ("B Detune Curve", 2.0),
            ("B Level", 0.3),
            ("F1 Cutoff", 6_500.0),
            ("F1 Resonance", 0.1),
            ("Mod 1 Amount", 0.12),
            ("Amp Attack", 3.0),
            ("Amp Sustain", 0.9),
            ("Amp Release", 320.0),
            ("Voice Mode", 2.0),
            ("Glide", 45.0),
            ("Chorus On", 1.0),
            ("Chorus Mix", 0.3),
            ("Delay On", 1.0),
            ("Delay Sync", 4.0),
            ("Delay Mix", 0.18),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.22),
            ("Level", 0.5),
        ],
    ),
    prism(
        "Hyper Smear Lead",
        &[
            ("A Unison", 16.0),
            ("A Detune", 0.55),
            ("A Detune Curve", 1.0),
            ("A Blend", 0.35),
            ("A Spread", 1.0),
            ("B On", 1.0),
            ("B Table", 2.0),
            ("B Position", 0.2),
            ("B Unison", 7.0),
            ("B Detune", 0.4),
            ("B Level", 0.35),
            ("F1 Cutoff", 5_000.0),
            ("F1 Drive", 0.3),
            ("Mod 1 Amount", 0.1),
            ("Amp Attack", 4.0),
            ("Amp Sustain", 0.95),
            ("Amp Release", 380.0),
            ("Voice Mode", 2.0),
            ("Glide", 55.0),
            ("Chorus On", 1.0),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.25),
            ("Level", 0.5),
        ],
    ),
    prism(
        "Scorch Glide Lead",
        &[
            ("A Warp Mode", 1.0),
            ("A Warp", 0.25),
            ("A Unison", 3.0),
            ("A Detune", 0.15),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 1.0),
            ("B Octave", -1.0),
            ("B Level", 0.4),
            ("F1 Cutoff", 3_800.0),
            ("F1 Resonance", 0.25),
            ("F1 Drive", 0.4),
            ("Mod 1 Amount", 0.2),
            ("Mod 2 Source", 5.0),
            ("Mod 2 Destination", 2.0),
            ("Mod 2 Amount", 0.15),
            ("LFO 2 Rate", 0.3),
            ("Amp Attack", 2.0),
            ("Amp Sustain", 0.9),
            ("Amp Release", 260.0),
            ("Voice Mode", 2.0),
            ("Glide", 140.0),
            ("Distortion On", 1.0),
            ("Distortion Shape", 1.0),
            ("Distortion Drive", 20.0),
            ("Distortion Mix", 0.6),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.18),
            ("Level", 0.4),
        ],
    ),
    prism(
        "Tar Slide Lead",
        &[
            ("A Table", 2.0),
            ("A Position", 0.35),
            ("A Unison", 2.0),
            ("A Detune", 0.12),
            ("Sub On", 1.0),
            ("Sub Shape", 3.0),
            ("Sub Level", 0.35),
            ("F1 Cutoff", 2_800.0),
            ("F1 Drive", 0.5),
            ("Mod 1 Amount", 0.15),
            ("Mod 2 Source", 4.0),
            ("Mod 2 Destination", 3.0),
            ("Mod 2 Amount", 0.012),
            ("LFO 1 Rate", 5.5),
            ("Amp Attack", 3.0),
            ("Amp Sustain", 0.9),
            ("Amp Release", 240.0),
            ("Voice Mode", 2.0),
            ("Glide", 180.0),
            ("Distortion On", 1.0),
            ("Distortion Shape", 2.0),
            ("Distortion Drive", 16.0),
            ("Distortion Mix", 0.55),
            ("Delay On", 1.0),
            ("Delay Sync", 3.0),
            ("Delay Mix", 0.15),
            ("Level", 0.4),
        ],
    ),
    prism(
        "Frost Spire Bell Lead",
        &[
            ("A Table", 8.0),
            ("A Position", 0.6),
            ("A Warp Mode", 5.0),
            ("A Warp", 0.2),
            ("B On", 1.0),
            ("B Table", 5.0),
            ("B Position", 0.1),
            ("B Octave", 2.0),
            ("B Level", 0.2),
            ("F1 Cutoff", 9_000.0),
            ("Mod 1 Amount", 0.0),
            ("Mod 2 Source", 1.0),
            ("Mod 2 Destination", 2.0),
            ("Mod 2 Amount", 0.4),
            ("Env 2 Decay", 600.0),
            ("Env 2 Sustain", 0.1),
            ("Amp Attack", 1.0),
            ("Amp Decay", 1_400.0),
            ("Amp Sustain", 0.45),
            ("Amp Release", 700.0),
            ("Voice Mode", 2.0),
            ("Glide", 70.0),
            ("Delay On", 1.0),
            ("Delay Sync", 4.0),
            ("Delay Mix", 0.25),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.3),
            ("Level", 0.55),
        ],
    ),
    // Plucks.
    prism(
        "Shard Saw Pluck",
        &[
            ("A Unison", 7.0),
            ("A Detune", 0.35),
            ("A Detune Curve", 2.0),
            ("A Spread", 1.0),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 1.0),
            ("B Octave", 1.0),
            ("B Level", 0.25),
            ("F1 Cutoff", 900.0),
            ("F1 Resonance", 0.2),
            ("Mod 1 Amount", 0.6),
            ("Env 2 Attack", 1.0),
            ("Env 2 Decay", 220.0),
            ("Env 2 Sustain", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Decay", 380.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 220.0),
            ("Delay On", 1.0),
            ("Delay Sync", 4.0),
            ("Delay Mix", 0.2),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.2),
            ("Level", 0.5),
        ],
    ),
    prism(
        "Laser Tick Pluck",
        &[
            ("A Unison", 4.0),
            ("A Detune", 0.2),
            ("A Detune Curve", 2.0),
            ("B On", 1.0),
            ("B Table", 9.0),
            ("B Position", 0.9),
            ("B Octave", 1.0),
            ("B Level", 0.35),
            ("F1 Cutoff", 2_500.0),
            ("Mod 1 Amount", 0.5),
            ("Env 2 Attack", 1.0),
            ("Env 2 Decay", 160.0),
            ("Env 2 Sustain", 0.0),
            ("Amp Attack", 0.5),
            ("Amp Decay", 280.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 160.0),
            ("Pitch Env Amount", 30.0),
            ("Pitch Env Decay", 35.0),
            ("Pitch Env Curve", 0.7),
            ("Delay On", 1.0),
            ("Delay Sync", 2.0),
            ("Delay Mix", 0.2),
            ("Level", 0.5),
        ],
    ),
    // Stabs and chords.
    prism(
        "Gate Bait Chords",
        &[
            ("A Unison", 7.0),
            ("A Detune", 0.3),
            ("A Detune Curve", 2.0),
            ("A Spread", 1.0),
            ("B On", 1.0),
            ("B Table", 2.0),
            ("B Position", 0.15),
            ("B Unison", 3.0),
            ("B Detune", 0.2),
            ("B Level", 0.3),
            ("F1 Cutoff", 4_500.0),
            ("Mod 1 Amount", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Sustain", 1.0),
            ("Amp Release", 30.0),
            ("Chorus On", 1.0),
            ("Chorus Mix", 0.3),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.2),
            ("Level", 0.35),
        ],
    ),
    prism(
        "Sixteenth Gate Stack",
        &[
            ("A Unison", 5.0),
            ("A Detune", 0.3),
            ("A Detune Curve", 2.0),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 0.66),
            ("B Octave", 1.0),
            ("B Level", 0.25),
            ("F1 Cutoff", 5_000.0),
            ("Mod 1 Amount", 0.0),
            ("LFO 4 Shape", 4.0),
            ("LFO 4 Sync", 1.0),
            ("LFO 4 Division", 1.0),
            ("LFO 4 Retrigger", 1.0),
            ("Mod 2 Source", 7.0),
            ("Mod 2 Destination", 15.0),
            ("Mod 2 Amount", 1.0),
            ("Amp Attack", 1.0),
            ("Amp Sustain", 1.0),
            ("Amp Release", 40.0),
            ("Delay On", 1.0),
            ("Delay Sync", 3.0),
            ("Delay Mix", 0.15),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.2),
            ("Level", 0.25),
        ],
    ),
    prism(
        "Bent Halo Stab",
        &[
            ("A Unison", 7.0),
            ("A Detune", 0.3),
            ("A Detune Curve", 2.0),
            ("B On", 1.0),
            ("B Table", 1.0),
            ("B Position", 0.4),
            ("B Octave", 1.0),
            ("B Level", 0.3),
            ("F1 Cutoff", 2_200.0),
            ("Mod 1 Amount", 0.35),
            ("Env 2 Decay", 300.0),
            ("Env 2 Sustain", 0.1),
            ("Amp Attack", 1.0),
            ("Amp Decay", 450.0),
            ("Amp Sustain", 0.15),
            ("Amp Release", 200.0),
            ("Pitch Env Amount", -12.0),
            ("Pitch Env Decay", 140.0),
            ("Pitch Env Curve", 0.3),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.25),
            ("Level", 0.45),
        ],
    ),
    prism(
        "Dive Hook Stab",
        &[
            ("A Table", 2.0),
            ("A Position", 0.1),
            ("A Unison", 4.0),
            ("A Detune", 0.25),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 0.66),
            ("B Octave", -1.0),
            ("B Level", 0.4),
            ("F1 Cutoff", 3_000.0),
            ("F1 Drive", 0.3),
            ("Mod 1 Amount", 0.3),
            ("Env 2 Decay", 250.0),
            ("Env 2 Sustain", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Decay", 380.0),
            ("Amp Sustain", 0.1),
            ("Amp Release", 150.0),
            ("Pitch Env Amount", 7.0),
            ("Pitch Env Decay", 220.0),
            ("Pitch Env Curve", 0.2),
            ("Distortion On", 1.0),
            ("Distortion Drive", 10.0),
            ("Distortion Mix", 0.4),
            ("Level", 0.45),
        ],
    ),
    // Bells.
    prism(
        "Opal Glass Bell",
        &[
            ("A Table", 5.0),
            ("A Position", 0.0),
            ("A Warp Mode", 5.0),
            ("A Warp", 0.35),
            ("B On", 1.0),
            ("B Table", 8.0),
            ("B Position", 0.8),
            ("B Octave", 1.0),
            ("B Level", 0.25),
            ("F1 Cutoff", 10_000.0),
            ("Mod 1 Amount", 0.0),
            ("Mod 2 Source", 1.0),
            ("Mod 2 Destination", 2.0),
            ("Mod 2 Amount", 0.5),
            ("Env 2 Decay", 400.0),
            ("Env 2 Sustain", 0.0),
            ("Amp Attack", 0.5),
            ("Amp Decay", 650.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 900.0),
            ("Delay On", 1.0),
            ("Delay Sync", 4.0),
            ("Delay Mix", 0.15),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.2),
            ("Level", 0.55),
        ],
    ),
    // Dark buzzy synths.
    prism(
        "Crimson Buzz Lead",
        &[
            ("A Table", 2.0),
            ("A Position", 0.8),
            ("A Warp Mode", 1.0),
            ("A Warp", 0.15),
            ("A Unison", 3.0),
            ("A Detune", 0.2),
            ("B On", 1.0),
            ("B Table", 0.0),
            ("B Position", 0.66),
            ("B Octave", -1.0),
            ("B Unison", 3.0),
            ("B Detune", 0.25),
            ("B Level", 0.45),
            ("F1 Cutoff", 480.0),
            ("F1 Resonance", 0.3),
            ("F1 Drive", 0.6),
            ("Mod 1 Amount", 0.1),
            ("Amp Attack", 2.0),
            ("Amp Sustain", 0.9),
            ("Amp Release", 250.0),
            ("Voice Mode", 2.0),
            ("Glide", 90.0),
            ("Distortion On", 1.0),
            ("Distortion Shape", 2.0),
            ("Distortion Drive", 20.0),
            ("Distortion Mix", 0.6),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.15),
            ("Level", 0.35),
        ],
    ),
    prism(
        "Grave Hum Synth",
        &[
            ("A Table", 0.0),
            ("A Position", 1.0),
            ("A Unison", 4.0),
            ("A Detune", 0.3),
            ("A Detune Curve", 1.0),
            ("B On", 1.0),
            ("B Table", 6.0),
            ("B Position", 0.3),
            ("B Fine (cents)", -12.0),
            ("B Level", 0.4),
            ("Sub On", 1.0),
            ("Sub Shape", 2.0),
            ("Sub Level", 0.3),
            ("F1 Cutoff", 550.0),
            ("F1 Resonance", 0.35),
            ("F1 Drive", 0.5),
            ("Mod 1 Amount", 0.2),
            ("Env 2 Decay", 700.0),
            ("Mod 2 Source", 5.0),
            ("Mod 2 Destination", 11.0),
            ("Mod 2 Amount", 0.08),
            ("LFO 2 Rate", 0.25),
            ("Amp Attack", 6.0),
            ("Amp Sustain", 0.85),
            ("Amp Release", 400.0),
            ("Distortion On", 1.0),
            ("Distortion Shape", 2.0),
            ("Distortion Drive", 18.0),
            ("Distortion Mix", 0.5),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.2),
            ("Level", 0.4),
        ],
    ),
    // Arp.
    prism(
        "Fever Saw Arp",
        &[
            ("A Unison", 5.0),
            ("A Detune", 0.3),
            ("A Detune Curve", 2.0),
            ("A Spread", 1.0),
            ("B On", 1.0),
            ("B Table", 2.0),
            ("B Position", 0.3),
            ("B Octave", 1.0),
            ("B Level", 0.25),
            ("F1 Cutoff", 1_400.0),
            ("F1 Resonance", 0.25),
            ("Mod 1 Amount", 0.45),
            ("Env 2 Attack", 1.0),
            ("Env 2 Decay", 140.0),
            ("Env 2 Sustain", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Decay", 220.0),
            ("Amp Sustain", 0.1),
            ("Amp Release", 120.0),
            ("Delay On", 1.0),
            ("Delay Sync", 4.0),
            ("Delay Feedback", 0.4),
            ("Delay Mix", 0.22),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.15),
            ("Level", 0.5),
        ],
    ),
];

#[cfg(test)]
mod tests {
    //! Renders every rage preset on one note and checks its level, its decay
    //! against its role and its brightness against its palette row.

    use std::collections::HashSet;

    use super::PRISM_RAGE;
    use crate::preset::{build_factory_preset, tags_of};
    use crate::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, Registry};

    const RATE: u32 = 48_000;
    const BLOCK: usize = 256;
    const SETUP: ProcessSetup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    const KEY: u8 = 60;
    /// The note is held this long, then released, then the tail rings.
    const HOLD_SECONDS: f32 = 1.0;
    const TOTAL_SECONDS: f32 = 1.5;
    /// -30 dBFS to -3 dBFS, as the rest of the genre bank.
    const PEAK_RANGE: std::ops::Range<f32> = 0.0316..0.7;
    /// Windows, in seconds, for the onset and the body of the note.
    const ONSET: (f32, f32) = (0.0, 0.1);
    const BODY: (f32, f32) = (0.6, 0.7);
    /// Body over onset loudness: presets whose amp sustain is at most
    /// `SHORT_SUSTAIN` must fall under the first, the rest stay over the
    /// second.
    const SHORT_MAX: f32 = 0.35;
    const HELD_MIN: f32 = 0.4;
    const SHORT_SUSTAIN: f64 = 0.2;
    /// Prism's own Amp Sustain default.
    const DEFAULT_SUSTAIN: f64 = 0.8;
    /// Spectral centroid of the onset, in hertz: bright rows (brightness
    /// from `BRIGHT_ROW`) must reach `BRIGHT_HZ`, dark rows (under
    /// `DARK_ROW`) stay under `DARK_HZ`.
    const BRIGHT_ROW: f32 = 0.6;
    const BRIGHT_HZ: f32 = 1_500.0;
    const DARK_ROW: f32 = 0.4;
    const DARK_HZ: f32 = 1_500.0;
    /// The gate check: slices of the held note, and the most the quietest
    /// may keep of the loudest.
    const GATE_WINDOW: f32 = 0.01;
    const GATE_SPAN: (f32, f32) = (0.2, 0.9);
    const GATE_DEPTH_MAX: f32 = 0.2;
    const MOD_ROWS: usize = 8;
    /// Prism's Amp modulation destination.
    const AMP_DEST: f64 = 15.0;
    const DFT_SIZE: usize = 4_096;
    const DFT_BINS: usize = 1_024;

    struct Render {
        left: Vec<f32>,
        peak: f32,
    }

    fn render(id: &str) -> Render {
        let entry = crate::preset::find_factory_preset(id).expect("registered");
        let preset = build_factory_preset(entry).expect("builds");
        let mut instance = Registry::with_builtins()
            .instantiate(&preset.config, &SETUP)
            .expect("instantiates");
        let note = NoteEvent {
            key: KEY,
            velocity: 1.0,
            channel: 0,
            note_id: None,
            glide: Default::default(),
            fine_pitch: 0.0,
        };
        let hold = (HOLD_SECONDS * RATE as f32) as usize;
        let total = (TOTAL_SECONDS * RATE as f32) as usize;
        let input = vec![0.0; BLOCK];
        let mut rendered = Render {
            left: Vec::with_capacity(total),
            peak: 0.0,
        };
        for start in (0..total).step_by(BLOCK) {
            let events = if start == 0 {
                vec![Event {
                    offset: 0,
                    kind: EventKind::NoteOn(note),
                }]
            } else if (start..start + BLOCK).contains(&hold) {
                vec![Event {
                    offset: (hold - start) as u32,
                    kind: EventKind::NoteOff(note),
                }]
            } else {
                Vec::new()
            };
            let (mut left, mut right) = (vec![f32::NAN; BLOCK], vec![f32::NAN; BLOCK]);
            let mut block = ProcessBlock {
                frames: BLOCK,
                inputs: [&input, &input],
                outputs: [&mut left, &mut right],
                sidechain: None,
                events: &events,
                transport: Default::default(),
            };
            instance.processor.process(&mut block);
            for sample in left.iter().chain(&right) {
                assert!(sample.is_finite(), "{id}: non-finite output");
                rendered.peak = rendered.peak.max(sample.abs());
            }
            rendered.left.extend_from_slice(&left);
        }
        rendered
    }

    fn rms(samples: &[f32], (from, to): (f32, f32)) -> f32 {
        let window = &samples[(from * RATE as f32) as usize..(to * RATE as f32) as usize];
        (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt()
    }

    /// Spectral centroid of the first `DFT_SIZE` frames after `from`, up to
    /// a quarter of the sample rate.
    fn centroid(samples: &[f32], from: f32) -> f32 {
        let start = (from * RATE as f32) as usize;
        let window = &samples[start..start + DFT_SIZE];
        let (mut weighted, mut total) = (0.0_f64, 0.0_f64);
        for bin in 1..DFT_BINS {
            let (mut re, mut im) = (0.0_f64, 0.0_f64);
            for (n, sample) in window.iter().enumerate() {
                let hann = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / DFT_SIZE as f64).cos();
                let angle = std::f64::consts::TAU * (bin * n) as f64 / DFT_SIZE as f64;
                re += f64::from(*sample) * hann * angle.cos();
                im -= f64::from(*sample) * hann * angle.sin();
            }
            let magnitude = re.hypot(im);
            weighted += magnitude * bin as f64;
            total += magnitude;
        }
        (weighted / total * f64::from(RATE) / DFT_SIZE as f64) as f32
    }

    /// Whether a modulation row drives the amp: a built-in trance gate.
    fn gates(entry: &crate::preset::FactoryPreset) -> bool {
        let value = |name: &str| {
            entry
                .values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        };
        (1..=MOD_ROWS).any(|row| value(&format!("Mod {row} Destination")) == Some(AMP_DEST))
    }

    /// Quietest over loudest `GATE_WINDOW` slice of the held note.
    fn chop_depth(samples: &[f32]) -> f32 {
        let step = GATE_WINDOW;
        let slices: Vec<f32> = (0..)
            .map(|index| GATE_SPAN.0 + index as f32 * step)
            .take_while(|from| from + step <= GATE_SPAN.1)
            .map(|from| rms(samples, (from, from + step)))
            .collect();
        let loudest = slices.iter().copied().fold(0.0, f32::max);
        let quietest = slices.iter().copied().fold(f32::MAX, f32::min);
        quietest / loudest
    }

    #[test]
    fn names_are_unique_and_every_preset_is_tagged_for_rage() {
        let mut names = HashSet::new();
        for entry in PRISM_RAGE {
            assert!(names.insert(entry.name), "{} twice", entry.name);
            let tags = tags_of(&entry.id()).expect("palette row");
            assert_eq!(tags.genres[0], crate::preset::Genre::Rage, "{}", entry.id());
        }
        assert_eq!(PRISM_RAGE.len(), 15);
    }

    #[test]
    fn rage_presets_sound_like_their_role() {
        let mut faults = Vec::new();
        for entry in PRISM_RAGE {
            let id = entry.id();
            let tags = tags_of(&id).expect("palette row");
            let render = render(&id);
            if !PEAK_RANGE.contains(&render.peak) {
                faults.push(format!("{id} peaks at {}", render.peak));
            }
            let body = rms(&render.left, BODY) / rms(&render.left, ONSET);
            let sustain = entry
                .values
                .iter()
                .find(|(name, _)| *name == "Amp Sustain")
                .map_or(DEFAULT_SUSTAIN, |(_, value)| *value);
            let short = sustain <= SHORT_SUSTAIN;
            if short && body >= SHORT_MAX {
                faults.push(format!("{id} does not decay: {body}"));
            }
            if !short && body <= HELD_MIN {
                faults.push(format!("{id} does not hold: {body}"));
            }
            if gates(entry) {
                let depth = chop_depth(&render.left);
                if depth >= GATE_DEPTH_MAX {
                    faults.push(format!("{id} does not gate: {depth}"));
                }
            }
            let hz = centroid(&render.left, 0.02);
            if tags.brightness >= BRIGHT_ROW && hz <= BRIGHT_HZ {
                faults.push(format!("{id} is dull: {hz} Hz"));
            }
            if tags.brightness < DARK_ROW && hz >= DARK_HZ {
                faults.push(format!("{id} is bright: {hz} Hz"));
            }
            println!(
                "{id}: peak {:.3} body {body:.2} centroid {hz:.0} Hz",
                render.peak
            );
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }
}
