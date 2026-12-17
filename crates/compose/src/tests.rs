//! Cross-module checks: every table entry works end to end.

use studio_core::config::{TEMPO_MAX, TEMPO_MIN};
use studio_core::ids::{ChannelId, NoteId};
use studio_core::time::TimeSignature;

use crate::*;

#[test]
fn every_genre_has_consistent_data() {
    for genre in Genre::ALL {
        let profile = genre_profile(genre);
        assert!(TEMPO_MIN <= profile.bpm_min.0 && profile.bpm_max.0 <= TEMPO_MAX);
        assert!(profile.bpm_min <= profile.bpm_default && profile.bpm_default <= profile.bpm_max);
        assert!(!profile.keys.is_empty() && !profile.progressions.is_empty());
        for entry in &profile.progressions {
            for key in &profile.keys {
                let key = Key::new(key.root, entry.scale);
                assert!(parse_progression(&entry.numerals, key).is_ok());
            }
        }
        let groove = groove(genre, 16).unwrap();
        assert!(groove.lanes.iter().all(|lane| lane.velocities.len() == 16));
        let plan = song_plan(genre, TimeSignature::default());
        assert_eq!(
            plan.total_bars,
            plan.sections.iter().map(|s| s.bars).sum::<u32>()
        );
    }
}

#[test]
fn schemas_and_json_round_trip() {
    let key: Key = serde_json::from_str(r#"{"root":"Bb","scale":"harmonic_minor"}"#).unwrap();
    assert_eq!(key.root.name(), "A#");
    assert!(serde_json::from_str::<Key>(r#"{"root":"H","scale":"major"}"#).is_err());
    let request: MotifRequest =
        serde_json::from_str(r#"{"key":{"root":"A","scale":"minor"},"seed":3}"#).unwrap();
    assert_eq!(request.steps, 16);
    let schema = serde_json::to_value(schemars::schema_for!(ArpRequest)).unwrap();
    assert!(schema["properties"]["chords"].is_object());
}

#[test]
fn chords_convert_into_a_sorted_pattern_lane() {
    let key = Key::new("C".parse().unwrap(), ScaleKind::Major);
    let chords: Vec<Chord> = parse_progression("ii-V-I", key)
        .unwrap()
        .iter()
        .map(|step| step.chord)
        .collect();
    let notes = chord_notes(&chords, Voicing::default(), 16, 0.8).unwrap();
    let mut next = 0;
    let lane = into_lane(&notes, ChannelId(1), || {
        next += 1;
        NoteId(next)
    });
    assert_eq!(lane.notes.len(), 9);
    assert!(lane.notes.windows(2).all(|p| p[0].start <= p[1].start));
    assert_eq!(lane.notes[8].start.0, 768);
}

#[test]
fn underground_genres_have_wire_names_tempos_and_mix_targets() {
    for (genre, name) in [
        (Genre::Jerk, "jerk"),
        (Genre::Plugg, "plugg"),
        (Genre::Pluggnb, "pluggnb"),
        (Genre::Rage, "rage"),
        (Genre::JerseyClub, "jersey_club"),
        (Genre::UkJerk, "uk_jerk"),
        (Genre::Rnb, "rnb"),
    ] {
        assert_eq!(serde_json::to_value(genre).unwrap(), name);
        assert_eq!(serde_json::from_value::<Genre>(name.into()).unwrap(), genre);
    }
    let jerk = genre_profile(Genre::Jerk);
    assert_eq!(jerk.bpm_default.0, 190.0);
    assert!(!jerk.notes.is_empty());
    for genre in [Genre::Jerk, Genre::Rage] {
        let mix = genre.mix_target();
        assert!((-11.0..=-10.0).contains(&mix.loudness_lufs), "{genre:?}");
        assert!(mix.center_core);
    }
    let rage = genre_profile(Genre::Rage);
    assert!(rage.bpm_min.0 <= 140.0 && rage.bpm_max.0 >= 170.0);
    let jersey = genre_profile(Genre::JerseyClub);
    assert!(jersey.bpm_min.0 >= 130.0 && jersey.bpm_max.0 <= 145.0);
    assert!(!Genre::House.mix_target().center_core);
    assert!(genre_profile(Genre::House).notes.is_empty());
}
