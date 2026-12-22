use super::*;
use crate::error::ComposeError;
use crate::feel::{ChordExtension, ChordRhythm};
use crate::theory::{Key, PitchClass, ScaleKind};

fn names(input: &str, root: &str, scale: ScaleKind) -> Vec<String> {
    let key = Key::new(root.parse().unwrap(), scale);
    parse_progression(input, key)
        .unwrap()
        .into_iter()
        .map(|step| step.name)
        .collect()
}

#[test]
fn progressions() {
    assert_eq!(names("ii-V-I", "C", ScaleKind::Major), ["Dm", "G", "C"]);
    assert_eq!(
        names("i-VI-III-VII", "A", ScaleKind::Minor),
        ["Am", "F", "C", "G"]
    );
    assert_eq!(names("iv V7 i", "A", ScaleKind::Minor), ["Dm", "E7", "Am"]);
    assert_eq!(
        names("bVII, Imaj7 viiø7", "C", ScaleKind::Major),
        ["A#", "Cmaj7", "Bm7b5"]
    );
}

/// Accidentals name the major scale's degree, so borrowed chords come out
/// the same in every mode and the genre library's `bII` is not the tonic.
#[test]
fn flat_and_sharp_degrees_ignore_the_mode() {
    for scale in [ScaleKind::Major, ScaleKind::Minor, ScaleKind::Phrygian] {
        assert_eq!(
            names("bII bIII bVI bVII", "C", scale),
            ["C#", "D#", "G#", "A#"],
            "{scale:?}"
        );
    }
    assert_eq!(names("i-bII", "C", ScaleKind::Phrygian), ["Cm", "C#"]);
    assert_eq!(names("#vii #iv", "C", ScaleKind::Minor), ["Bm", "F#m"]);
    assert_eq!(names("#IV", "C", ScaleKind::Lydian), ["F#"]);
    for genre in crate::genre::Genre::ALL {
        for entry in crate::genre::genre_profile(genre).progressions {
            let key = Key::new(PitchClass::default(), entry.scale);
            for step in parse_progression(&entry.numerals, key).unwrap() {
                let tonic = step.numeral.trim_matches(|c: char| !"iIvVb#".contains(c));
                assert!(
                    step.chord.root != key.root || tonic.eq_ignore_ascii_case("i"),
                    "{} in {:?} lands on the tonic",
                    step.numeral,
                    entry.scale
                );
            }
        }
    }
}

#[test]
fn bad_numerals() {
    let key = Key::new(PitchClass::default(), ScaleKind::Major);
    for input in ["viii", "x", "Ii", "Vfoo", "bb"] {
        assert!(parse_progression(input, key).is_err(), "{input}");
    }
    assert_eq!(
        parse_progression(" - ", key),
        Err(ComposeError::EmptyProgression)
    );
}

#[test]
fn voicing_stays_in_range() {
    for root in 0..12 {
        for quality in ChordQuality::ALL {
            let chord = Chord::new(PitchClass::new(root), quality);
            for style in [VoicingStyle::Close, VoicingStyle::Spread] {
                for inversion in 0..6 {
                    let voicing = Voicing {
                        style,
                        inversion,
                        low: 48,
                        high: 84,
                    };
                    let keys = voice_chord(chord, voicing).unwrap();
                    assert!(keys.iter().all(|key| (48..=84).contains(key)));
                    assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
                    let mut got: Vec<u8> = keys.iter().map(|key| key % 12).collect();
                    let mut want: Vec<u8> =
                        chord.pitches().iter().map(|pitch| pitch.value()).collect();
                    got.sort_unstable();
                    want.sort_unstable();
                    assert_eq!(got, want);
                }
            }
        }
    }
}

#[test]
fn inversion_and_narrow_range() {
    let c = Chord::new(PitchClass::default(), ChordQuality::Major);
    let first = Voicing {
        inversion: 1,
        ..Voicing::default()
    };
    assert_eq!(voice_chord(c, first).unwrap(), [52, 55, 60]);
    let narrow = Voicing {
        low: 60,
        high: 64,
        ..Voicing::default()
    };
    assert_eq!(
        voice_chord(c, narrow),
        Err(ComposeError::RangeTooNarrow { low: 60, high: 64 })
    );
}

fn a_minor() -> Key {
    Key::new("A".parse().unwrap(), ScaleKind::Minor)
}

fn chords_of(input: &str, key: Key) -> Vec<Chord> {
    parse_progression(input, key)
        .unwrap()
        .into_iter()
        .map(|step| step.chord)
        .collect()
}

#[test]
fn extensions_stay_diatonic() {
    let key = a_minor();
    let named = |extension| -> Vec<String> {
        chords_of("i-VI-III-VII-v", key)
            .into_iter()
            .map(|c| extend_chord(c, key, extension).name())
            .collect()
    };
    assert_eq!(named(ChordExtension::None), ["Am", "F", "C", "G", "Em"]);
    assert_eq!(
        named(ChordExtension::Sevenths),
        ["Am7", "Fmaj7", "Cmaj7", "G7", "Em7"]
    );
    assert_eq!(
        named(ChordExtension::Ninths),
        ["Am9", "Fmaj9", "Cmaj9", "G9", "Em7"]
    );
    let borrowed = Chord::new("A#".parse().unwrap(), ChordQuality::Major);
    assert_eq!(
        extend_chord(borrowed, key, ChordExtension::Ninths),
        borrowed
    );
    let written = Chord::new("E".parse().unwrap(), ChordQuality::Dominant7);
    assert_eq!(extend_chord(written, key, ChordExtension::Ninths), written);
    for genre in crate::genre::Genre::ALL {
        for entry in crate::genre::genre_profile(genre).progressions {
            let key = Key::new("D".parse().unwrap(), entry.scale);
            for chord in chords_of(&entry.numerals, key) {
                let in_key = |c: Chord| c.pitches().iter().all(|p| key.contains(p.value()));
                if !in_key(chord) {
                    continue;
                }
                for extension in [ChordExtension::Sevenths, ChordExtension::Ninths] {
                    let extended = extend_chord(chord, key, extension);
                    assert!(in_key(extended), "{} in {:?}", extended.name(), entry.scale);
                }
            }
        }
    }
}

#[test]
fn voice_leading_moves_less_than_block_chords() {
    let chords = chords_of("i-VI-III-VII", a_minor());
    let block: Vec<Vec<u8>> = chords
        .iter()
        .map(|c| voice_chord(*c, Voicing::default()).unwrap())
        .collect();
    let led = voice_lead(&chords, Voicing::default(), 64).unwrap();
    let total = |voicings: &[Vec<u8>]| -> u32 {
        voicings
            .windows(2)
            .map(|p| voice_movement(&p[0], &p[1]))
            .sum()
    };
    assert!(
        total(&led) < total(&block),
        "{} vs {}",
        total(&led),
        total(&block)
    );
    assert!(total(&led) <= 8, "{led:?}");
    let common = |a: &[u8], b: &[u8]| a.iter().filter(|k| b.contains(k)).count();
    assert_eq!(
        common(&led[0], &led[1]),
        2,
        "Am to F holds A and C: {led:?}"
    );
    for (chord, keys) in chords.iter().zip(&led) {
        let mut got: Vec<u8> = keys.iter().map(|k| k % 12).collect();
        let mut want: Vec<u8> = chord.pitches().iter().map(|p| p.value()).collect();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want);
    }
}

#[test]
fn voice_leading_keeps_a_pleasant_register() {
    let key = Key::new("C".parse().unwrap(), ScaleKind::Major);
    let chords = chords_of("I-IV-V-I-vi-ii-V-I-iii-vi-IV-V-I-IV-ii-V", key);
    let voicing = Voicing {
        low: 36,
        high: 96,
        ..Voicing::default()
    };
    for keys in voice_lead(&chords, voicing, 62).unwrap() {
        let mean = keys.iter().map(|k| f32::from(*k)).sum::<f32>() / keys.len() as f32;
        assert!((54.0..=70.0).contains(&mean), "{keys:?}");
        assert!(keys.iter().all(|k| (36..=96).contains(k)));
    }
}

fn part(rhythm: ChordRhythm) -> ChordPart {
    chord_part(&ChordPartRequest {
        rhythm: Some(rhythm),
        humanize: Some(crate::groove::Humanize::OFF),
        ..ChordPartRequest::new(chords_of("i-VI-III-VII", a_minor()), 32)
    })
    .unwrap()
}

#[test]
fn chord_rhythms_shape_the_part() {
    let onsets = |part: &ChordPart| -> Vec<u64> {
        let mut starts: Vec<u64> = part.notes.iter().map(|n| n.start.0 / 24).collect();
        starts.dedup();
        starts
    };
    let sustained = part(ChordRhythm::Sustained);
    assert_eq!(onsets(&sustained), [0, 32, 64, 96]);
    assert!(sustained.notes.iter().all(|n| n.length.0 < 32 * 24));
    let pumps = part(ChordRhythm::Pumps);
    assert!(onsets(&pumps).iter().all(|s| s % 4 == 2));
    assert_eq!(onsets(&pumps).len(), 4 * 8);
    let stabs = part(ChordRhythm::Stabs);
    assert!(onsets(&stabs).len() > 4 * 4);
    assert!(stabs.notes.iter().all(|n| n.length.0 <= 2 * 24));
    let broken = part(ChordRhythm::Broken);
    let mut starts: Vec<u64> = broken.notes.iter().map(|n| n.start.0).collect();
    let before = starts.len();
    starts.dedup();
    assert_eq!(
        starts.len(),
        before,
        "broken chords play one tone at a time"
    );
    for part in [&sustained, &pumps, &stabs, &broken] {
        assert!(
            part.notes
                .iter()
                .all(|n| n.start.0 + n.length.0 <= 128 * 24)
        );
    }
}

#[test]
fn chord_velocities_are_shaped() {
    let sustained = part(ChordRhythm::Sustained);
    let first: Vec<&crate::note::ComposedNote> =
        sustained.notes.iter().filter(|n| n.start.0 == 0).collect();
    let top = first.iter().max_by_key(|n| n.key).unwrap();
    assert!(
        first
            .iter()
            .all(|n| n.key == top.key || n.velocity < top.velocity)
    );
    let pumps = part(ChordRhythm::Stabs);
    let at = |step: u64| {
        pumps
            .notes
            .iter()
            .find(|n| n.start.0 == step * 24)
            .map(|n| n.velocity)
            .unwrap()
    };
    assert!(at(0) > at(3));
    assert!(sustained.notes.iter().all(|n| n.velocity < 1.0));
}

#[test]
fn genres_color_and_spread_chords() {
    let request = |genre| ChordPartRequest {
        key: Some(a_minor()),
        genre: Some(genre),
        ..ChordPartRequest::new(chords_of("i-VI-III-VII", a_minor()), 16)
    };
    let lofi = chord_part(&request(crate::genre::Genre::Lofi)).unwrap();
    assert!(lofi.chords.iter().all(|c| c.intervals().len() >= 4));
    let trap = chord_part(&request(crate::genre::Genre::Trap)).unwrap();
    assert_eq!(trap.chords[0].quality, ChordQuality::Minor);
    let cinematic = chord_part(&request(crate::genre::Genre::Cinematic)).unwrap();
    let span = |keys: &Vec<u8>| keys.last().unwrap() - keys.first().unwrap();
    assert!(
        cinematic.voicings.iter().all(|k| span(k) >= 12),
        "{:?}",
        cinematic.voicings
    );
    let house = chord_part(&request(crate::genre::Genre::House)).unwrap();
    assert_eq!(house.rhythm, ChordRhythm::Stabs);
    let plain = chord_part(&ChordPartRequest {
        voice_leading: Some(false),
        ..ChordPartRequest::new(chords_of("i-VI", a_minor()), 16)
    })
    .unwrap();
    assert_eq!(
        plain.voicings[1],
        voice_chord(plain.chords[1], Voicing::default()).unwrap()
    );
    assert_eq!(
        chord_part(&request(crate::genre::Genre::Rnb)),
        chord_part(&request(crate::genre::Genre::Rnb))
    );
}
