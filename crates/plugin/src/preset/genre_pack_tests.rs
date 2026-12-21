//! Render checks for the genre pack: every preset plays a few full-velocity
//! notes across its range, and each must peak between -30 and -6 dBFS, hold
//! no DC, stay finite and free of denormals, and fall silent soon after its
//! release. Every Stack factory preset gets the DC checks too, since Stack's
//! filter drive is where uneven waves pick up an offset.

#![allow(clippy::panic, reason = "test")]

use super::factory::{build_factory_preset, factory_entries};
use super::genre_pack::GENRE_PACK;
use super::palette::{Genre, SoundRole, tags_of};
use crate::builtin::STACK_ID;
use crate::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorConfig, Registry};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};
/// Seconds each note is held before its release.
const HOLD: f32 = 0.6;
/// Quietest and loudest peak a note may reach: -30 and -6 dBFS.
const FLOOR: f32 = 0.0316;
const CEILING: f32 = 0.501;
/// Level under which the output counts as silent: -60 dBFS.
const SILENCE: f32 = 0.001;
/// Seconds of output under `SILENCE` that mark the end of the tail.
const QUIET_RUN: f32 = 0.1;
/// Seconds after the release by which a sound must be silent, and the
/// longer bound for the drones.
const TAIL_LIMIT: f32 = 5.0;
const DRONE_TAIL_LIMIT: f32 = 12.0;
/// Largest mean of either channel over a whole note.
const DC_LIMIT: f32 = 0.005;
/// Ids of genre pack sounds that hold until released and ring for a long
/// time after, so the tail check gives them the drone bound.
const DRONES: &[&str] = &[
    "Instruments/Stack/Ambient Glacier Pad",
    "Instruments/Stack/Ambient Air Drone",
    "Instruments/Stack/Cinematic Dark Strings",
];

/// Seconds a key is held for the sustained DC check, and the window at its
/// end the mean is taken over, long enough for whole cycles to average out.
const SUSTAIN_HOLD: f32 = 2.0;
const SUSTAIN_WINDOW: f32 = 1.0;
/// Genre pack presets each genre must lead with.
const PER_GENRE: usize = 3;

/// What one note measured.
#[derive(Debug)]
struct Take {
    peak: f32,
    /// Largest channel mean.
    dc: f32,
    /// Seconds from the release to silence; `None` if it rang past the bound.
    tail: Option<f32>,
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

/// Keys spanning the range a role plays in.
fn keys(role: SoundRole) -> [u8; 3] {
    match role {
        SoundRole::Kick => [33, 36, 40],
        SoundRole::SubBass | SoundRole::Bass => [31, 36, 43],
        _ => [48, 60, 72],
    }
}

/// Holds `key` for `HOLD` seconds, releases it and renders until silence or
/// `limit` seconds after the release.
fn play(config: &ProcessorConfig, key: u8, limit: f32) -> Take {
    let mut instance = Registry::with_builtins()
        .instantiate(config, &SETUP)
        .expect("instantiates");
    let release = (HOLD * RATE as f32) as usize / BLOCK * BLOCK;
    let end = release + (limit * RATE as f32) as usize;
    let quiet_run = (QUIET_RUN * RATE as f32) as usize;
    let input = vec![0.0_f32; BLOCK];
    let (mut peak, mut sums, mut frames) = (0.0_f32, [0.0_f64; 2], 0_usize);
    let mut quiet = 0_usize;
    let mut tail = None;
    for start in (0..end).step_by(BLOCK) {
        let events = if start == 0 {
            vec![Event {
                offset: 0,
                kind: EventKind::NoteOn(note(key)),
            }]
        } else if start == release {
            vec![Event {
                offset: 0,
                kind: EventKind::NoteOff(note(key)),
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
        for (frame, (l, r)) in left.iter().zip(&right).enumerate() {
            for (channel, sample) in [*l, *r].into_iter().enumerate() {
                assert!(sample.is_finite(), "non-finite output on key {key}");
                assert!(
                    !sample.is_subnormal(),
                    "denormal output on key {key}: {sample:e} at {}",
                    start + frame
                );
                peak = peak.max(sample.abs());
                sums[channel] += f64::from(sample);
            }
            frames += 1;
            if start + frame >= release {
                if l.abs().max(r.abs()) < SILENCE {
                    quiet += 1;
                } else {
                    quiet = 0;
                }
            }
        }
        if quiet >= quiet_run {
            tail = Some((start + BLOCK - quiet_run - release) as f32 / RATE as f32);
            break;
        }
    }
    let dc = sums
        .iter()
        .map(|sum| (sum / frames as f64).abs() as f32)
        .fold(0.0, f32::max);
    Take { peak, dc, tail }
}

/// Largest channel mean over the last `SUSTAIN_WINDOW` seconds of a key
/// held for `SUSTAIN_HOLD` seconds.
fn held_dc(config: &ProcessorConfig, key: u8) -> f32 {
    let mut instance = Registry::with_builtins()
        .instantiate(config, &SETUP)
        .expect("instantiates");
    let end = (SUSTAIN_HOLD * RATE as f32) as usize;
    let from = end - (SUSTAIN_WINDOW * RATE as f32) as usize;
    let input = vec![0.0_f32; BLOCK];
    let (mut sums, mut frames) = ([0.0_f64; 2], 0_usize);
    for start in (0..end).step_by(BLOCK) {
        let events = [Event {
            offset: 0,
            kind: EventKind::NoteOn(note(key)),
        }];
        let (mut left, mut right) = (vec![0.0_f32; BLOCK], vec![0.0_f32; BLOCK]);
        let mut block = ProcessBlock {
            frames: BLOCK,
            inputs: [&input, &input],
            outputs: [&mut left, &mut right],
            sidechain: None,
            events: if start == 0 { &events } else { &[] },
            transport: Default::default(),
        };
        instance.processor.process(&mut block);
        if start >= from {
            for (sum, channel) in sums.iter_mut().zip([&left, &right]) {
                *sum += channel.iter().map(|sample| f64::from(*sample)).sum::<f64>();
            }
            frames += BLOCK;
        }
    }
    sums.iter()
        .map(|sum| (sum / frames as f64).abs() as f32)
        .fold(0.0, f32::max)
}

#[test]
fn every_stack_factory_preset_holds_no_dc() {
    let mut failures = Vec::new();
    let mut checked = 0;
    for entry in factory_entries().filter(|entry| entry.processor == STACK_ID) {
        let id = entry.id();
        let role = tags_of(&id).map_or(SoundRole::Lead, |tags| tags.role);
        let preset = build_factory_preset(entry).unwrap_or_else(|error| panic!("{id}: {error}"));
        for key in keys(role) {
            let note_dc = play(&preset.config, key, TAIL_LIMIT).dc;
            let held = held_dc(&preset.config, key);
            if note_dc.max(held) > DC_LIMIT {
                failures.push(format!(
                    "{id} key {key}: DC {note_dc:.4} over the note, {held:.4} held"
                ));
            }
        }
        checked += 1;
    }
    assert!(checked > 0, "no Stack presets");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn genre_pack_presets_are_level_clean_and_decay() {
    let mut failures = Vec::new();
    for entry in GENRE_PACK {
        let id = entry.id();
        let tags = tags_of(&id).unwrap_or_else(|| panic!("{id} has no palette row"));
        let preset = build_factory_preset(entry).unwrap_or_else(|error| panic!("{id}: {error}"));
        let limit = if DRONES.contains(&id.as_str()) {
            DRONE_TAIL_LIMIT
        } else {
            TAIL_LIMIT
        };
        for key in keys(tags.role) {
            let take = play(&preset.config, key, limit);
            if !(FLOOR..=CEILING).contains(&take.peak) {
                failures.push(format!("{id} key {key}: peak {:.3}", take.peak));
            }
            if take.dc > DC_LIMIT {
                failures.push(format!("{id} key {key}: DC {:.4}", take.dc));
            }
            if take.tail.is_none() {
                failures.push(format!(
                    "{id} key {key}: still sounding {limit} s after release"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_genre_leads_a_few_genre_pack_presets() {
    for genre in Genre::ALL {
        let count = GENRE_PACK
            .iter()
            .filter(|entry| {
                tags_of(&entry.id()).is_some_and(|tags| tags.genres.first() == Some(&genre))
            })
            .count();
        assert!(
            count >= PER_GENRE,
            "{genre:?} leads {count} genre pack presets"
        );
    }
}

#[test]
fn every_drone_is_in_the_pack() {
    for drone in DRONES {
        assert!(
            GENRE_PACK.iter().any(|entry| entry.id() == *drone),
            "{drone} is not a genre pack preset"
        );
    }
}
