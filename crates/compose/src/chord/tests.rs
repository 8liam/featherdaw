use super::*;
use crate::error::ComposeError;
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
