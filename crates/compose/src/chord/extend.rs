//! Diatonic sevenths and ninths on plain triads.

use crate::config::SEMITONES;
use crate::feel::ChordExtension;
use crate::theory::Key;

use super::config::*;
use super::types::{Chord, ChordQuality};

/// Semitones from the chord root to the key tone `steps` scale steps above it,
/// or `None` when the root is not a degree of the key.
fn diatonic_above(chord: Chord, key: Key, steps: usize) -> Option<u8> {
    let degrees = key.scale.degrees();
    let root = (chord.root.value() + SEMITONES - key.root.value()) % SEMITONES;
    let index = degrees.iter().position(|degree| *degree == root)?;
    let target = degrees.get((index + steps) % degrees.len())?;
    Some((target + SEMITONES - root) % SEMITONES)
}

/// The chord with its diatonic seventh (and ninth) added. Only plain major,
/// minor and diminished triads on a degree of the key change; written sevenths,
/// suspensions and borrowed chords stay as they are, so no added tone leaves
/// the key.
pub fn extend_chord(chord: Chord, key: Key, extension: ChordExtension) -> Chord {
    if extension == ChordExtension::None {
        return chord;
    }
    let Some(seventh) = diatonic_above(chord, key, SEVENTH_STEPS) else {
        return chord;
    };
    let with_seventh = match (chord.quality, seventh) {
        (ChordQuality::Major, MAJOR_SEVENTH) => ChordQuality::Major7,
        (ChordQuality::Major, MINOR_SEVENTH) => ChordQuality::Dominant7,
        (ChordQuality::Minor, MINOR_SEVENTH) => ChordQuality::Minor7,
        (ChordQuality::Diminished, MINOR_SEVENTH) => ChordQuality::HalfDiminished7,
        (ChordQuality::Diminished, DIMINISHED_SEVENTH) => ChordQuality::Diminished7,
        _ => return chord,
    };
    let ninth_fits = diatonic_above(chord, key, NINTH_STEPS) == Some(MAJOR_NINTH_CLASS);
    let quality = match (extension, with_seventh) {
        (ChordExtension::Ninths, ChordQuality::Major7) if ninth_fits => ChordQuality::Major9,
        (ChordExtension::Ninths, ChordQuality::Dominant7) if ninth_fits => ChordQuality::Dominant9,
        (ChordExtension::Ninths, ChordQuality::Minor7) if ninth_fits => ChordQuality::Minor9,
        (_, quality) => quality,
    };
    Chord::new(chord.root, quality)
}
