//! Renders every Prism bass, pad and FX preset through a short phrase and
//! checks its level, its low end and, for the basses, that it is mono.

#![allow(clippy::panic, reason = "test")]

use super::PRISM_BASS;
use crate::builtin::PRISM_ID;
use crate::preset::{FactoryPreset, SoundRole, build_factory_preset, tags_of};
use crate::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, Registry};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};
/// Peak range of one phrase: -30 dBFS to -3 dBFS, as for the genre bank.
const FLOOR: f32 = 0.0316;
const CEILING: f32 = 0.7;
/// Bass phrases play around C1 and C2; pads and FX around C3.
const BASS_KEY: u8 = 36;
const OTHER_KEY: u8 = 48;
/// Corner of the low band a bass must fill.
const LOW_HZ: f64 = 120.0;
/// Share of a bass phrase's energy that must sit below `LOW_HZ`.
const LOW_SHARE: f64 = 0.3;
/// Most side energy a bass may have against its mid energy.
const SIDE_SHARE: f64 = 0.001;

/// A note: start and end in seconds, and its key offset from the root.
type Note = (f64, f64, i8);

/// A bass riff with a legato slide, then a held note.
const BASS_PHRASE: [Note; 4] = [
    (0.0, 0.4, 0),
    (0.5, 0.9, 0),
    (0.85, 1.4, 7),
    (1.5, 2.4, -12),
];
/// One long held chord tone and a second note over it.
const HELD_PHRASE: [Note; 2] = [(0.0, 3.0, 0), (1.0, 3.0, 7)];
const PHRASE_SECONDS: f64 = 4.0;

fn is_bass(entry: &FactoryPreset) -> bool {
    tags_of(&entry.id())
        .is_some_and(|tags| matches!(tags.role, SoundRole::Bass | SoundRole::SubBass))
}

fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

/// Left and right output of one preset playing `phrase` on `root`.
fn render(entry: &FactoryPreset, root: u8, phrase: &[Note]) -> (Vec<f32>, Vec<f32>) {
    let preset = build_factory_preset(entry).expect("builds");
    let mut instance = Registry::with_builtins()
        .instantiate(&preset.config, &SETUP)
        .expect("instantiates");
    let frames = (PHRASE_SECONDS * f64::from(RATE)) as usize;
    let at = |seconds: f64| (seconds * f64::from(RATE)) as usize;
    let mut timeline: Vec<(usize, EventKind)> = phrase
        .iter()
        .flat_map(|&(start, end, offset)| {
            let key = root.saturating_add_signed(offset);
            [
                (at(start), EventKind::NoteOn(note(key))),
                (at(end), EventKind::NoteOff(note(key))),
            ]
        })
        .collect();
    timeline.sort_by_key(|(frame, _)| *frame);
    let (mut left, mut right) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    let silence = [0.0_f32; BLOCK];
    for start in (0..frames).step_by(BLOCK) {
        let events: Vec<Event> = timeline
            .iter()
            .filter(|(frame, _)| (start..start + BLOCK).contains(frame))
            .map(|(frame, kind)| Event {
                offset: (frame - start) as u32,
                kind: *kind,
            })
            .collect();
        let (mut l, mut r) = (vec![0.0_f32; BLOCK], vec![0.0_f32; BLOCK]);
        let mut block = ProcessBlock {
            frames: BLOCK,
            inputs: [&silence, &silence],
            outputs: [&mut l, &mut r],
            sidechain: None,
            events: &events,
            transport: Default::default(),
        };
        instance.processor.process(&mut block);
        left.extend_from_slice(&l);
        right.extend_from_slice(&r);
    }
    (left, right)
}

/// Energy of a signal, and of its part below `LOW_HZ` (two one-pole
/// low-passes in series).
fn energies(signal: impl Iterator<Item = f64>) -> (f64, f64) {
    let coef = 1.0 - (-std::f64::consts::TAU * LOW_HZ / f64::from(RATE)).exp();
    let (mut first, mut second) = (0.0, 0.0);
    let (mut total, mut low) = (0.0, 0.0);
    for sample in signal {
        first += coef * (sample - first);
        second += coef * (first - second);
        total += sample * sample;
        low += second * second;
    }
    (total, low)
}

#[test]
fn the_bank_has_fifteen_prism_presets_with_tags() {
    assert_eq!(PRISM_BASS.len(), 15);
    for entry in PRISM_BASS {
        assert_eq!(entry.processor, PRISM_ID);
        assert!(tags_of(&entry.id()).is_some(), "{} has no tags", entry.id());
    }
}

#[test]
fn every_preset_plays_a_clean_phrase_and_basses_stay_low_and_mono() {
    let mut failures = Vec::new();
    for entry in PRISM_BASS {
        let bass = is_bass(entry);
        let (root, phrase) = if bass {
            (BASS_KEY, &BASS_PHRASE[..])
        } else {
            (OTHER_KEY, &HELD_PHRASE[..])
        };
        let (left, right) = render(entry, root, phrase);
        let peak = left
            .iter()
            .chain(&right)
            .map(|sample| {
                assert!(sample.is_finite(), "{} is not finite", entry.name);
                sample.abs()
            })
            .fold(0.0_f32, f32::max);
        let mid = left.iter().zip(&right).map(|(l, r)| f64::from(l + r) * 0.5);
        let side = left.iter().zip(&right).map(|(l, r)| f64::from(l - r) * 0.5);
        let (mid_total, mid_low) = energies(mid);
        let (side_total, _) = energies(side);
        let low_share = mid_low / mid_total.max(f64::MIN_POSITIVE);
        let side_share = side_total / mid_total.max(f64::MIN_POSITIVE);
        eprintln!(
            "{:<22} peak {peak:.3} low {low_share:.2} side {side_share:.4}",
            entry.name
        );
        if !(FLOOR..CEILING).contains(&peak) {
            failures.push(format!("{} peaks at {peak}", entry.name));
        }
        if bass && low_share <= LOW_SHARE {
            failures.push(format!(
                "{} has {low_share} of its energy below {LOW_HZ} Hz",
                entry.name
            ));
        }
        if bass && side_share >= SIDE_SHARE {
            failures.push(format!("{} is not mono: side {side_share}", entry.name));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// What a preset is for, checked on its rendered phrase.
#[derive(Clone, Copy)]
enum Intent {
    /// Gets louder and brighter while held.
    Rises,
    /// Falls in pitch after the hit.
    Falls,
    /// Pulses in level while held.
    Pulses,
    /// Fills the stereo field.
    Wide,
    /// Changes its tone while held.
    Moves,
}

const INTENTS: [(&str, Intent); 12] = [
    ("Skyline Riser", Intent::Rises),
    ("Floor Drop Impact", Intent::Falls),
    ("Wobble Pulse Bass", Intent::Pulses),
    ("Tremor Pulse Pad", Intent::Pulses),
    ("Shard Glitch", Intent::Pulses),
    ("Ashen Pad", Intent::Wide),
    ("Throat Choir Pad", Intent::Wide),
    ("Cold Cathedral Drone", Intent::Wide),
    ("Smog Atmosphere", Intent::Wide),
    ("Midnight Reese", Intent::Moves),
    ("Gravel Growl", Intent::Moves),
    ("Scanline Bass", Intent::Moves),
];
/// Window for level and brightness readings, in seconds.
const WINDOW: f64 = 0.01;
/// Loudest against quietest window a pulsing preset must reach.
const PULSE_RATIO: f64 = 2.0;
/// Window for tone readings, in seconds.
const TONE_WINDOW: f64 = 0.05;
/// Brightest against darkest tone window a moving preset must reach.
const MOVE_RATIO: f64 = 1.3;
/// Least side energy against mid energy of a wide preset.
const WIDE_SHARE: f64 = 0.05;

/// RMS and zero crossings per second of `signal` between two times.
fn reading(signal: &[f32], from: f64, to: f64) -> (f64, f64) {
    let part = &signal[(from * f64::from(RATE)) as usize..(to * f64::from(RATE)) as usize];
    let energy: f64 = part.iter().map(|s| f64::from(*s).powi(2)).sum();
    let crossings = part
        .windows(2)
        .filter(|pair| (pair[0] >= 0.0) != (pair[1] >= 0.0))
        .count();
    (
        (energy / part.len() as f64).sqrt(),
        crossings as f64 / (to - from),
    )
}

#[test]
fn each_preset_does_what_its_name_promises() {
    let mut failures = Vec::new();
    for (name, intent) in INTENTS {
        let entry = PRISM_BASS
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("{name} is not in the bank"));
        let (root, phrase) = if is_bass(entry) {
            (BASS_KEY, &[(0.0, 2.0, 0)][..])
        } else {
            (OTHER_KEY, &HELD_PHRASE[..1])
        };
        let (left, right) = render(entry, root, phrase);
        let ok = match intent {
            Intent::Rises => {
                let (early_level, early_bright) = reading(&left, 0.2, 0.7);
                let (late_level, late_bright) = reading(&left, 2.4, 2.9);
                eprintln!(
                    "{name}: level {early_level:.4} to {late_level:.4}, \
                     crossings {early_bright:.0} to {late_bright:.0}"
                );
                late_level > 2.0 * early_level && late_bright > early_bright
            }
            Intent::Falls => {
                let (_, early) = reading(&left, 0.02, 0.2);
                let (_, late) = reading(&left, 1.2, 1.6);
                eprintln!("{name}: crossings {early:.0} to {late:.0}");
                late < 0.5 * early
            }
            Intent::Pulses => {
                let levels: Vec<f64> = (0..50)
                    .map(|index| {
                        let from = 0.5 + index as f64 * WINDOW;
                        reading(&left, from, from + WINDOW).0
                    })
                    .collect();
                let loud = levels.iter().copied().fold(0.0, f64::max);
                let quiet = levels.iter().copied().fold(f64::MAX, f64::min);
                eprintln!("{name}: windows {quiet:.4} to {loud:.4}");
                loud > PULSE_RATIO * quiet
            }
            Intent::Wide => {
                let mid = left.iter().zip(&right).map(|(l, r)| f64::from(l + r) * 0.5);
                let side = left.iter().zip(&right).map(|(l, r)| f64::from(l - r) * 0.5);
                let share = energies(side).0 / energies(mid).0;
                eprintln!("{name}: side {share:.3}");
                share > WIDE_SHARE
            }
            Intent::Moves => {
                let tones: Vec<f64> = (0..36)
                    .map(|index| {
                        let from = 0.1 + index as f64 * TONE_WINDOW;
                        reading(&left, from, from + TONE_WINDOW).1
                    })
                    .collect();
                let bright = tones.iter().copied().fold(0.0, f64::max);
                let dark = tones.iter().copied().fold(f64::MAX, f64::min);
                eprintln!("{name}: crossings {dark:.0} to {bright:.0}");
                bright > MOVE_RATIO * dark
            }
        };
        if !ok {
            failures.push(name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
