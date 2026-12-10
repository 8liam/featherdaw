use super::*;
use crate::chord::{Chord, ChordQuality};
use crate::theory::{Key, PitchClass, ScaleKind};

fn chords() -> Vec<Chord> {
    vec![
        Chord::new(PitchClass::new(9), ChordQuality::Minor),
        Chord::new(PitchClass::new(5), ChordQuality::Major),
    ]
}

fn arp(mode: ArpMode, seed: u64) -> ArpRequest {
    ArpRequest {
        chords: chords(),
        mode,
        steps_per_chord: 16,
        rate_steps: 2,
        low: 57,
        high: 69,
        velocity: 0.8,
        seed,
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
    ] {
        let request = BassRequest {
            chords: chords(),
            rhythm,
            steps_per_chord: 12,
            low: 36,
            velocity: 0.9,
        };
        let notes = bassline(&request).unwrap();
        assert!(notes.iter().all(|n| {
            let end = n.start.0 + n.length.0;
            end <= if n.start.0 < 288 { 288 } else { 576 }
        }));
    }
    let request = BassRequest {
        chords: chords(),
        rhythm: BassRhythm::Sustain,
        steps_per_chord: 16,
        low: 36,
        velocity: 0.9,
    };
    let roots: Vec<u8> = bassline(&request).unwrap().iter().map(|n| n.key).collect();
    assert_eq!(roots, [45, 41]);
}

#[test]
fn motif_is_seeded_and_in_scale() {
    let key = Key::new(PitchClass::new(2), ScaleKind::MinorPentatonic);
    let request = |seed| MotifRequest {
        key,
        seed,
        steps: 64,
        low: 62,
        high: 81,
        velocity: 0.7,
    };
    for seed in 0..50 {
        let notes = motif(&request(seed)).unwrap();
        assert_eq!(Ok(&notes), motif(&request(seed)).as_ref());
        assert!(
            notes
                .iter()
                .all(|n| key.contains(n.key) && (62..=81).contains(&n.key))
        );
        assert!(notes.iter().all(|n| n.start.0 + n.length.0 <= 64 * 24));
        assert_eq!(PitchClass::of_key(notes[notes.len() - 1].key), key.root);
    }
    assert_ne!(motif(&request(1)), motif(&request(2)));
}
