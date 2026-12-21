//! Render checks for the Prism jerk, plugg and pluggnb presets: each plays
//! a held note and a short phrase, and its level, brightness and envelope
//! must fit its role.

#![allow(clippy::panic, reason = "test")]

use std::f32::consts::TAU;

use super::palette::{SoundRole, tags_of};
use super::prism_jerk::PRISM_JERK;
use crate::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorConfig, Registry};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};
/// Key every check plays: C4, the middle of a jerk or plugg melody.
const KEY: u8 = 60;
/// Seconds a held note sounds before its release, and the tail after it.
const HOLD: f32 = 1.5;
const TAIL: f32 = 1.0;
/// Quietest and loudest peak on one full-velocity note: -30 and -3 dBFS.
const FLOOR: f32 = 0.0316;
const CEILING: f32 = 0.7;
/// Window the attack, sustain and centroid are measured over, in seconds.
const EARLY: (f32, f32) = (0.03, 0.2);
const LATE: (f32, f32) = (1.1, 1.4);
/// Frames of the centroid's DFT window and its highest bin in Hz.
const DFT_FRAMES: usize = 2_048;
const DFT_TOP_HZ: f32 = 12_000.0;

/// What one rendered note sounds like.
#[derive(Debug)]
struct Shape {
    peak: f32,
    /// RMS of the late window over the early one while the key is held.
    sustain: f32,
    /// Seconds from the note start to half the peak.
    attack: f32,
    /// Spectral centroid of the early window in Hz.
    centroid: f32,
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

/// Left channel of `notes` (start and length in seconds, key) played in
/// order; fails on any non-finite sample.
fn render(config: &ProcessorConfig, notes: &[(f32, f32, u8)], seconds: f32) -> Vec<f32> {
    let mut instance = Registry::with_builtins()
        .instantiate(config, &SETUP)
        .expect("instantiates");
    let frames = (seconds * RATE as f32) as usize;
    let frame = |time: f32| (time * RATE as f32) as usize;
    let mut out = Vec::with_capacity(frames);
    let input = vec![0.0_f32; BLOCK];
    for start in (0..frames).step_by(BLOCK) {
        let mut events = Vec::new();
        for &(at, length, key) in notes {
            for (time, on) in [(at, true), (at + length, false)] {
                let offset = frame(time);
                if (start..start + BLOCK).contains(&offset) {
                    let kind = if on {
                        EventKind::NoteOn(note(key))
                    } else {
                        EventKind::NoteOff(note(key))
                    };
                    events.push(Event {
                        offset: (offset - start) as u32,
                        kind,
                    });
                }
            }
        }
        events.sort_by_key(|event| event.offset);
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
        for (l, r) in left.iter().zip(&right) {
            assert!(l.is_finite() && r.is_finite(), "non-finite output");
        }
        out.extend_from_slice(&left);
    }
    out
}

fn window(samples: &[f32], (from, to): (f32, f32)) -> &[f32] {
    let at = |time: f32| ((time * RATE as f32) as usize).min(samples.len());
    &samples[at(from)..at(to)]
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// Amplitude-weighted mean frequency of a Hann-windowed DFT.
fn centroid(samples: &[f32]) -> f32 {
    let frames = samples.len().min(DFT_FRAMES);
    let bin_hz = RATE as f32 / frames as f32;
    let top = (DFT_TOP_HZ / bin_hz) as usize;
    let (mut weighted, mut total) = (0.0, 0.0);
    for bin in 1..top {
        let (mut re, mut im) = (0.0_f32, 0.0_f32);
        for (n, sample) in samples[..frames].iter().enumerate() {
            let hann = 0.5 - 0.5 * (TAU * n as f32 / frames as f32).cos();
            let angle = TAU * (bin * n) as f32 / frames as f32;
            re += sample * hann * angle.cos();
            im -= sample * hann * angle.sin();
        }
        let magnitude = re.hypot(im);
        weighted += magnitude * bin as f32 * bin_hz;
        total += magnitude;
    }
    weighted / total.max(f32::EPSILON)
}

fn shape(config: &ProcessorConfig) -> Shape {
    let samples = render(config, &[(0.0, HOLD, KEY)], HOLD + TAIL);
    let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    let half = samples
        .iter()
        .position(|s| s.abs() >= peak * 0.5)
        .unwrap_or(0);
    Shape {
        peak,
        sustain: rms(window(&samples, LATE)) / rms(window(&samples, EARLY)).max(f32::EPSILON),
        attack: half as f32 / RATE as f32,
        centroid: centroid(window(&samples, EARLY)),
    }
}

fn built() -> Vec<(String, SoundRole, ProcessorConfig)> {
    PRISM_JERK
        .iter()
        .map(|entry| {
            let role = tags_of(&entry.id())
                .unwrap_or_else(|| panic!("{} has no tags", entry.id()))
                .role;
            let config = super::build_factory_preset(entry).expect("builds").config;
            (entry.id(), role, config)
        })
        .collect()
}

#[test]
fn prism_jerk_presets_fit_their_roles() {
    for (id, role, config) in built() {
        let shape = shape(&config);
        assert!(
            (FLOOR..CEILING).contains(&shape.peak),
            "{id} peaks at {}",
            shape.peak
        );
        match role {
            // Bells ring out under a held key; plucks and arps die fast.
            SoundRole::Bell => {
                assert!(shape.sustain < 0.5, "{id} rings on: {shape:?}");
                assert!(shape.centroid > 1_000.0, "{id} is dull: {shape:?}");
                assert!(shape.attack < 0.02, "{id} is slow: {shape:?}");
            }
            SoundRole::Pluck | SoundRole::Arp => {
                assert!(shape.sustain < 0.25, "{id} rings on: {shape:?}");
                assert!(shape.attack < 0.02, "{id} is slow: {shape:?}");
            }
            // Pads swell in and hold.
            SoundRole::Pad => {
                assert!(shape.attack > 0.15, "{id} is not soft: {shape:?}");
                assert!(shape.sustain > 0.6, "{id} fades: {shape:?}");
            }
            // Leads hold their level for the melody.
            SoundRole::Lead => {
                assert!(shape.sustain > 0.6, "{id} fades: {shape:?}");
                assert!(shape.attack < 0.12, "{id} is slow: {shape:?}");
            }
            // Keys strike, then settle.
            SoundRole::Keys => {
                assert!(shape.attack < 0.03, "{id} is slow: {shape:?}");
                assert!(
                    (0.1..0.9).contains(&shape.sustain),
                    "{id} does not settle: {shape:?}"
                );
            }
            _ => panic!("{id} has an unexpected role {role:?}"),
        }
        // Glassy, airy sounds: never dull, never harsh.
        assert!(
            (300.0..4_000.0).contains(&shape.centroid),
            "{id} centroid {} Hz",
            shape.centroid
        );
    }
}

#[test]
fn prism_jerk_presets_play_a_phrase_cleanly() {
    // A quick four-note figure with overlaps, as a jerk melody plays it.
    let phrase = [
        (0.0, 0.2, 72),
        (0.18, 0.2, 75),
        (0.36, 0.2, 79),
        (0.54, 0.5, 77),
    ];
    for (id, _, config) in built() {
        let samples = render(&config, &phrase, 2.0);
        let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!((FLOOR..1.0).contains(&peak), "{id} phrase peaks at {peak}");
        let tail = rms(window(&samples, (1.9, 2.0)));
        assert!(tail < peak, "{id} grows after the phrase: {tail}");
    }
}
