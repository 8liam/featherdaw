//! Scale membership and quantizing.

use crate::config::{MAX_MIDI_KEY, SEMITONES};
use crate::error::ComposeError;
use crate::note::ComposedNote;

use super::config::*;
use super::types::{Key, PitchClass, ScaleKind};

impl ScaleKind {
    /// Every supported scale.
    pub const ALL: [Self; 12] = [
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::MajorPentatonic,
        Self::MinorPentatonic,
        Self::Blues,
    ];

    /// Semitones above the tonic, ascending.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => MAJOR,
            Self::Minor => MINOR,
            Self::Dorian => DORIAN,
            Self::Phrygian => PHRYGIAN,
            Self::Lydian => LYDIAN,
            Self::Mixolydian => MIXOLYDIAN,
            Self::Locrian => LOCRIAN,
            Self::HarmonicMinor => HARMONIC_MINOR,
            Self::MelodicMinor => MELODIC_MINOR,
            Self::MajorPentatonic => MAJOR_PENTATONIC,
            Self::MinorPentatonic => MINOR_PENTATONIC,
            Self::Blues => BLUES,
        }
    }

    /// The seven degrees roman numerals count in. Pentatonic and blues
    /// scales borrow them from major or minor.
    pub(crate) fn degrees(self) -> &'static [u8] {
        match self {
            Self::MajorPentatonic => MAJOR,
            Self::MinorPentatonic | Self::Blues => MINOR,
            other => other.intervals(),
        }
    }
}

impl Key {
    /// A tonic and a scale.
    pub fn new(root: PitchClass, scale: ScaleKind) -> Self {
        Self { root, scale }
    }

    /// The pitch classes of the scale, starting at the tonic.
    pub fn pitches(self) -> Vec<PitchClass> {
        self.scale
            .intervals()
            .iter()
            .map(|step| self.root.transposed(i32::from(*step)))
            .collect()
    }

    /// Whether the MIDI key is in the scale.
    pub fn contains(self, key: u8) -> bool {
        let degree = (key % SEMITONES + SEMITONES - self.root.value()) % SEMITONES;
        self.scale.intervals().contains(&degree)
    }

    /// Every scale key from `low` to `high`.
    pub fn keys_in(self, low: u8, high: u8) -> Vec<u8> {
        (low..=high.min(MAX_MIDI_KEY))
            .filter(|key| self.contains(*key))
            .collect()
    }

    /// The nearest scale key. A tie goes to the lower key, as in the piano roll.
    pub fn quantize(self, key: u8) -> u8 {
        let key = key.min(MAX_MIDI_KEY);
        (0..SEMITONES)
            .flat_map(|distance| [key.checked_sub(distance), key.checked_add(distance)])
            .flatten()
            .find(|candidate| *candidate <= MAX_MIDI_KEY && self.contains(*candidate))
            .unwrap_or(key)
    }
}

/// All notes moved onto the scale.
pub fn quantize_notes(notes: &[ComposedNote], key: Key) -> Vec<ComposedNote> {
    notes
        .iter()
        .map(|note| ComposedNote {
            key: key.quantize(note.key),
            ..*note
        })
        .collect()
}

/// Checks that `low..=high` is a usable key range.
pub(crate) fn check_range(low: u8, high: u8) -> Result<(), ComposeError> {
    if low > high || high > MAX_MIDI_KEY {
        return Err(ComposeError::InvalidRange { low, high });
    }
    Ok(())
}
