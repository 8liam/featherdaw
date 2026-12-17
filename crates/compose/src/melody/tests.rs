use super::*;
use crate::chord::{Chord, ChordQuality};
use crate::feel::ApproachStyle;
use crate::genre::Genre;
use crate::groove::Humanize;
use crate::note::{ComposedNote, Glide};
use crate::theory::{Key, PitchClass, ScaleKind};

fn chords() -> Vec<Chord> {
    vec![
        Chord::new(PitchClass::new(9), ChordQuality::Minor),
        Chord::new(PitchClass::new(5), ChordQuality::Major),
    ]
}

fn four_chords() -> Vec<Chord> {
    [
        (9, ChordQuality::Minor),
        (5, ChordQuality::Major),
        (0, ChordQuality::Major),
        (7, ChordQuality::Major),
    ]
    .into_iter()
    .map(|(root, quality)| Chord::new(PitchClass::new(root), quality))
    .collect()
}

fn arp(mode: ArpMode, seed: u64) -> ArpRequest {
    ArpRequest {
        mode,
        rate_steps: 2,
        low: 57,
        high: 69,
        velocity: 0.8,
        seed,
        ..ArpRequest::new(chords())
    }
}

#[test]
fn arp_orders_and_seeds() {
    let keys = |mode| -> Vec<u8> {
        let notes = arpeggiate(&arp(mode, 1)).unwrap();
        notes.iter().take(7).map(|n| n.key).collect()
    };
    assert_eq!(keys(ArpMode::Up), [57, 60, 64, 69, 57, 60, 64]);
    assert_eq!(keys(ArpMode::Down), [69, 64, 60, 57, 69, 64, 60]);
    assert_eq!(keys(ArpMode::UpDown), [57, 60, 64, 69, 64, 60, 57]);
    assert_eq!(
        arpeggiate(&arp(ArpMode::Random, 4)),
        arpeggiate(&arp(ArpMode::Random, 4))
    );
    assert_ne!(
        arpeggiate(&arp(ArpMode::Random, 4)),
        arpeggiate(&arp(ArpMode::Random, 5))
    );
    let plain = ArpRequest {
        humanize: Some(Humanize::OFF),
        ..arp(ArpMode::Up, 1)
    };
    let notes = arpeggiate(&plain).unwrap();
    assert!(notes[0].velocity > notes[1].velocity, "downbeat accent");
}

fn bass(rhythm: BassRhythm, steps_per_chord: u32) -> BassRequest {
    BassRequest {
        rhythm: Some(rhythm),
        steps_per_chord,
        low: 36,
        velocity: 0.9,
        ..BassRequest::new(chords())
    }
}

#[test]
fn bass_follows_roots_and_cuts_at_changes() {
    for rhythm in [
        BassRhythm::Sustain,
        BassRhythm::Eighths,
        BassRhythm::Offbeat,
        BassRhythm::Octaves,
        BassRhythm::Syncopated,
        BassRhythm::Sub808,
        BassRhythm::Glide808,
        BassRhythm::Rolling,
        BassRhythm::Stabs,
    ] {
        for genre in [None, Some(Genre::Lofi), Some(Genre::Trap)] {
            let request = BassRequest {
                genre,
                ..bass(rhythm, 12)
            };
            let notes = plain(request);
            assert!(notes.iter().all(|n| {
                let end = n.start.0 + n.length.0;
                end <= if n.start.0 < 288 { 288 } else { 576 }
            }));
        }
    }
    let roots: Vec<u8> = bassline(&bass(BassRhythm::Sustain, 16))
        .unwrap()
        .iter()
        .map(|n| n.key)
        .collect();
    assert_eq!(roots, [45, 41]);
}

fn plain(request: BassRequest) -> Vec<ComposedNote> {
    bassline(&BassRequest {
        humanize: Some(Humanize::OFF),
        ..request
    })
    .unwrap()
}

#[test]
fn bass_accents_downbeats() {
    let notes = plain(bass(BassRhythm::Eighths, 16));
    let at = |tick: u64| notes.iter().find(|n| n.start.0 == tick).unwrap().velocity;
    assert!(at(0) > at(48), "beat 1 over the and of 1");
    assert!(notes.iter().all(|n| n.velocity < 1.0));
}

#[test]
fn bass_locks_to_the_kick() {
    let kick = vec![
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.2, 0.0,
    ];
    let notes = plain(BassRequest {
        kick: Some(kick),
        ..bass(BassRhythm::Sustain, 16)
    });
    let starts: Vec<u64> = notes.iter().map(|n| n.start.0 / 24).collect();
    assert_eq!(starts, [0, 7, 10, 16, 23, 26]);
    assert!(notes.iter().all(|n| n.length.0 <= 8 * 24));
    assert!(
        bassline(&BassRequest {
            kick: Some(vec![2.0]),
            ..bass(BassRhythm::Sustain, 16)
        })
        .is_err()
    );
}

#[test]
fn bass_follows_per_beat_notes_and_busyness() {
    let notes = plain(BassRequest {
        beats: Some(vec![Some(0), None, Some(12), Some(7)]),
        ..bass(BassRhythm::Sustain, 16)
    });
    let keys: Vec<(u64, u8)> = notes.iter().map(|n| (n.start.0 / 24, n.key)).collect();
    assert_eq!(
        keys,
        [(0, 45), (8, 57), (12, 52), (16, 41), (24, 53), (28, 48)]
    );
    let count = |busyness| {
        plain(BassRequest {
            busyness: Some(busyness),
            ..bass(BassRhythm::Eighths, 64)
        })
        .len()
    };
    assert!(count(0.0) < count(0.5));
    assert!(count(0.5) < count(1.0));
}

#[test]
fn bass_approaches_chord_changes() {
    let request = BassRequest {
        approach: Some(ApproachStyle::Chromatic),
        ..bass(BassRhythm::Eighths, 16)
    };
    let notes = plain(BassRequest {
        chords: four_chords(),
        ..request
    });
    // A to F falls, so the lead-in sits a semitone above F (F#2 is 42).
    let lead = notes.iter().find(|n| n.start.0 == 14 * 24).unwrap();
    assert_eq!(lead.key, 42);
    let last = notes.iter().find(|n| n.start.0 == 62 * 24).unwrap();
    assert_eq!(last.key, 43 + 7, "no lead-in after the last chord");
    let genre = plain(BassRequest {
        genre: Some(Genre::Pop),
        ..BassRequest::new(four_chords())
    });
    assert!(
        genre
            .iter()
            .any(|n| n.start.0 == 14 * 24 && n.key == 45 + 7)
    );
}

#[test]
fn eight_oh_eights_glide_and_jump_octaves() {
    let notes = plain(BassRequest {
        genre: Some(Genre::Trap),
        ..BassRequest::new(four_chords())
    });
    assert!(notes.iter().any(|n| n.glide == Glide::Portamento));
    let low = notes.iter().map(|n| n.key).min().unwrap();
    let high = notes.iter().map(|n| n.key).max().unwrap();
    assert!(high - low >= 12, "octave jumps");
    let house = plain(BassRequest {
        genre: Some(Genre::House),
        ..BassRequest::new(four_chords())
    });
    assert!(house.iter().all(|n| n.glide == Glide::Off));
    assert!(
        house.iter().all(|n| (n.start.0 / 24) % 4 == 2),
        "offbeat house bass"
    );
    let dnb = plain(BassRequest {
        genre: Some(Genre::Dnb),
        ..BassRequest::new(four_chords())
    });
    assert!(dnb.len() >= 4 * 5, "rolling");
    let ambient = plain(BassRequest {
        genre: Some(Genre::Ambient),
        ..BassRequest::new(four_chords())
    });
    assert_eq!(ambient.len(), 4, "sustained sub");
}

fn motif_request(seed: u64, steps: u32) -> MotifRequest {
    MotifRequest {
        steps,
        low: 62,
        high: 81,
        velocity: 0.7,
        ..MotifRequest::new(
            Key::new(PitchClass::new(2), ScaleKind::MinorPentatonic),
            seed,
        )
    }
}

#[test]
fn motif_is_seeded_and_in_scale() {
    let key = Key::new(PitchClass::new(2), ScaleKind::MinorPentatonic);
    for seed in 0..50 {
        let notes = motif(&motif_request(seed, 64)).unwrap();
        assert_eq!(Ok(&notes), motif(&motif_request(seed, 64)).as_ref());
        assert!(
            notes
                .iter()
                .all(|n| key.contains(n.key) && (62..=81).contains(&n.key))
        );
        assert!(notes.iter().all(|n| n.start.0 + n.length.0 <= 64 * 24));
        assert_eq!(PitchClass::of_key(notes[notes.len() - 1].key), key.root);
    }
    assert_ne!(motif(&motif_request(1, 64)), motif(&motif_request(2, 64)));
    assert!(motif(&motif_request(1, 16)).unwrap().len() >= 2);
}

#[test]
fn motif_phrases_breathe_and_resolve() {
    let key = Key::new(PitchClass::new(9), ScaleKind::Minor);
    for seed in 0..40 {
        let request = MotifRequest {
            steps: 128,
            low: 60,
            high: 84,
            chords: Some(four_chords()),
            steps_per_chord: 32,
            humanize: Some(Humanize::OFF),
            ..MotifRequest::new(key, seed)
        };
        let notes = motif(&request).unwrap();
        let tones = |step: u64| -> Vec<u8> {
            let chord = four_chords()[(step / 32) as usize % 4];
            chord.pitches().iter().map(|p| p.value()).collect()
        };
        // Rests: silence between some notes, and at every phrase end.
        let gaps = notes
            .windows(2)
            .filter(|p| p[0].start.0 + p[0].length.0 < p[1].start.0)
            .count();
        assert!(gaps >= 4, "seed {seed}: {gaps} gaps");
        // Strong beats land on chord tones.
        for note in notes.iter().filter(|n| (n.start.0 / 24) % 4 == 0) {
            assert!(
                tones(note.start.0 / 24).contains(&(note.key % 12)),
                "seed {seed}"
            );
        }
        // Ends on a chord tone of the last chord.
        let last = notes.last().unwrap();
        assert!(tones(last.start.0 / 24).contains(&(last.key % 12)));
        // Inside each call and response, mostly stepwise.
        let keys = key.keys_in(60, 84);
        let degree = |k: u8| keys.iter().position(|x| *x == k).unwrap() as i64;
        let moves: Vec<i64> = notes
            .windows(2)
            .filter(|p| p[0].start.0 / (16 * 24) == p[1].start.0 / (16 * 24))
            .map(|p| degree(p[1].key) - degree(p[0].key))
            .collect();
        let steps = moves.iter().filter(|m| m.abs() <= 2).count();
        assert!(steps * 5 >= moves.len() * 3, "seed {seed}: {moves:?}");
        assert!(
            moves.iter().all(|m| m.abs() <= 7),
            "seed {seed}: leap over an octave"
        );
        // Repetition: the second phrase opens like the first.
        let opening = |from: u64| -> Vec<u64> {
            notes
                .iter()
                .filter(|n| (from..from + 8).contains(&(n.start.0 / 24)))
                .map(|n| n.start.0 / 24 - from)
                .collect()
        };
        assert_eq!(opening(0), opening(32), "seed {seed}");
    }
}
