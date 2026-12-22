//! Notes, chords and drum hits found in synthesized audio.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

mod common;

use common::{RATE, chord, closed_hat, kick, phrase, snare};
use studio_analysis::AnalysisError;
use studio_analysis::notes::{
    ChordOptions, DrumOptions, DrumPart, MelodicOptions, chord_notes, drum_hits, melodic_notes,
};
use studio_core::HeardNote;

const C4: f32 = 261.63;
const D4: f32 = 293.66;
const E4: f32 = 329.63;
/// Largest timing error allowed, in seconds.
const TOLERANCE: f64 = 0.010;

fn secs(frame: usize) -> f64 {
    frame as f64 / f64::from(RATE)
}

/// Checks `found` against (start, end, key) in seconds.
fn assert_notes(found: &[HeardNote], expected: &[(f64, f64, u8)]) {
    let view: Vec<_> = found
        .iter()
        .map(|note| (secs(note.start), secs(note.end), note.key))
        .collect();
    assert_eq!(found.len(), expected.len(), "{view:?}");
    for ((start, end, key), wanted) in view.iter().zip(expected) {
        assert_eq!(*key, wanted.2, "{view:?}");
        assert!((start - wanted.0).abs() <= TOLERANCE, "{view:?}");
        assert!((end - wanted.1).abs() <= TOLERANCE, "{view:?}");
    }
}

fn silence(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize]
}

/// Adds `sound` to `into` at `start` seconds.
fn mix(into: &mut [f32], sound: &[f32], start: f64, gain: f32) {
    let from = (start * f64::from(RATE)).round() as usize;
    for (slot, sample) in into.iter_mut().skip(from).zip(sound) {
        *slot += sample * gain;
    }
}

#[test]
fn a_sine_melody_gives_its_three_notes() {
    let found =
        melodic_notes(&phrase(&[C4, D4, E4], 0.5), RATE, MelodicOptions::default()).unwrap();
    assert_notes(&found, &[(0.0, 0.5, 60), (0.5, 1.0, 62), (1.0, 1.5, 64)]);
    assert!(found.iter().all(|note| note.bend.is_empty()));
}

#[test]
fn a_legato_sine_melody_changes_note_in_time() {
    // One phase runs through, so nothing but the pitch marks the notes.
    let mut phase = 0.0_f32;
    let samples: Vec<f32> = [C4, D4, E4]
        .into_iter()
        .flat_map(|hz| std::iter::repeat_n(hz, RATE as usize / 2))
        .map(|hz| {
            phase = (phase + hz / RATE as f32).fract();
            0.5 * (std::f32::consts::TAU * phase).sin()
        })
        .collect();
    let found = melodic_notes(&samples, RATE, MelodicOptions::default()).unwrap();
    assert_notes(&found, &[(0.0, 0.5, 60), (0.5, 1.0, 62), (1.0, 1.5, 64)]);
}

#[test]
fn pauses_and_repeated_notes_keep_their_places() {
    let mut samples = silence(2.0);
    mix(&mut samples, &common::tone(C4, 0.3), 0.23, 1.0);
    mix(&mut samples, &common::tone(E4, 0.25), 0.8, 0.25);
    mix(&mut samples, &common::tone(E4, 0.3), 1.05, 0.25);
    let found = melodic_notes(&samples, RATE, MelodicOptions::default()).unwrap();
    assert_notes(
        &found,
        &[(0.23, 0.53, 60), (0.8, 1.05, 64), (1.05, 1.35, 64)],
    );
    assert_eq!(found[0].velocity, 1.0);
    assert!((found[1].velocity - 0.5).abs() < 0.05, "{found:?}");
    let long = MelodicOptions {
        min_note_secs: 0.28,
        ..MelodicOptions::default()
    };
    let found = melodic_notes(&samples, RATE, long).unwrap();
    assert!(
        found.iter().all(|note| secs(note.end - note.start) >= 0.28),
        "{found:?}"
    );
}

#[test]
fn bends_follow_the_pitch_inside_a_note() {
    // Vibrato of 40 cents either way, five times a second.
    let mut phase = 0.0_f32;
    let samples: Vec<f32> = (0..RATE)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            let semitones = 0.4 * (std::f32::consts::TAU * 5.0 * t).sin();
            phase = (phase + C4 * 2.0_f32.powf(semitones / 12.0) / RATE as f32).fract();
            0.5 * (std::f32::consts::TAU * phase).sin()
        })
        .collect();
    let options = MelodicOptions {
        bends: true,
        ..MelodicOptions::default()
    };
    let found = melodic_notes(&samples, RATE, options).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let bend = &found[0].bend;
    let top = bend.iter().map(|p| p.semitones).fold(f32::MIN, f32::max);
    let low = bend.iter().map(|p| p.semitones).fold(f32::MAX, f32::min);
    assert!((0.3..0.5).contains(&top), "{top}");
    assert!((-0.5..-0.3).contains(&low), "{low}");
}

#[test]
fn chords_give_their_strongest_pitches() {
    let hz = |key: u8| 440.0 * 2.0_f32.powf((f32::from(key) - 69.0) / 12.0);
    // Four harmonics each, so the overtones must not become notes.
    let rich = |keys: &[u8]| {
        let mut samples = silence(0.8);
        for key in keys {
            for n in 1..=4_u8 {
                let gain = 0.5 / f32::from(n);
                mix(
                    &mut samples,
                    &chord(&[hz(*key) * f32::from(n)], 0.8),
                    0.0,
                    gain,
                );
            }
        }
        samples
    };
    let chords: [&[u8]; 3] = [&[60, 64, 67], &[57, 60, 64], &[53, 57, 60, 64]];
    let samples: Vec<f32> = chords.iter().flat_map(|keys| rich(keys)).collect();
    let found = chord_notes(&samples, RATE, ChordOptions::default()).unwrap();
    for (index, keys) in chords.iter().enumerate() {
        let start = index as f64 * 0.8;
        let mut heard: Vec<u8> = found
            .iter()
            .filter(|note| (secs(note.start) - start).abs() < 0.03)
            .map(|note| note.key)
            .collect();
        heard.sort_unstable();
        assert_eq!(&heard, keys, "chord {index}: {found:?}");
    }
    let one = ChordOptions {
        voices: 1,
        ..ChordOptions::default()
    };
    assert_eq!(chord_notes(&samples, RATE, one).unwrap().len(), 3);
}

#[test]
fn a_drum_loop_is_classified() {
    use DrumPart::{Hat, Kick, Snare};
    // Two bars at 120 BPM in eighths and sixteenths, with a second bar that
    // moves the kicks, and levels that change from hit to hit.
    let step = 0.125;
    let hits = [
        (0, Kick),
        (2, Hat),
        (4, Snare),
        (6, Hat),
        (7, Hat),
        (8, Kick),
        (10, Kick),
        (12, Snare),
        (14, Hat),
        (15, Hat),
        (16, Kick),
        (18, Hat),
        (19, Kick),
        (20, Snare),
        (22, Hat),
        (23, Snare),
        (24, Hat),
        (26, Kick),
        (28, Snare),
        (30, Hat),
    ];
    let mut samples = silence(4.2);
    for (index, (at, part)) in hits.into_iter().enumerate() {
        let sound = match part {
            Kick => kick(0.4),
            Snare => snare(),
            Hat => closed_hat(),
        };
        let gain = [0.8, 0.6, 0.7][index % 3];
        mix(&mut samples, &sound, f64::from(at) * step, gain);
    }
    let found = drum_hits(&samples, RATE, DrumOptions::default()).unwrap();
    let right = hits
        .iter()
        .filter(|(at, part)| {
            let start = f64::from(*at) * step;
            let mut here = found
                .iter()
                .filter(|hit| (secs(hit.start) - start).abs() <= TOLERANCE);
            here.next().is_some_and(|hit| hit.part == *part) && here.next().is_none()
        })
        .count();
    let view: Vec<_> = found.iter().map(|h| (secs(h.start), h.part)).collect();
    eprintln!("{right} of {} right, {} found", hits.len(), found.len());
    assert!(right * 10 >= hits.len() * 9, "{right} right: {view:?}");
    assert!(found.len() <= hits.len() + 2, "{view:?}");
}

#[test]
fn a_hat_on_a_kick_is_heard_as_both() {
    let mut samples = silence(2.0);
    for beat in 0..4 {
        let start = f64::from(beat) * 0.5;
        mix(&mut samples, &closed_hat(), start + 0.25, 0.7);
        if beat % 2 == 0 {
            mix(&mut samples, &kick(0.3), start, 0.8);
            mix(&mut samples, &closed_hat(), start, 0.7);
        } else {
            mix(&mut samples, &kick(0.3), start, 0.8);
        }
    }
    let found = drum_hits(&samples, RATE, DrumOptions::default()).unwrap();
    let count = |part| found.iter().filter(|hit| hit.part == part).count();
    assert_eq!((count(DrumPart::Kick), count(DrumPart::Hat)), (4, 6));
}

#[test]
fn silence_has_no_notes_and_no_audio_is_refused() {
    let quiet = silence(1.0);
    assert!(
        melodic_notes(&quiet, RATE, MelodicOptions::default())
            .unwrap()
            .is_empty()
    );
    assert!(
        chord_notes(&quiet, RATE, ChordOptions::default())
            .unwrap()
            .is_empty()
    );
    assert!(
        drum_hits(&quiet, RATE, DrumOptions::default())
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        drum_hits(&[], RATE, DrumOptions::default()),
        Err(AnalysisError::Empty)
    ));
    assert!(matches!(
        melodic_notes(&quiet, 0, MelodicOptions::default()),
        Err(AnalysisError::InvalidSampleRate)
    ));
}
