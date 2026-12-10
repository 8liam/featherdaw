//! Note naming and transposition.

use crate::config::{FLAT, MAX_MIDI_KEY, SEMITONES, SHARP};
use crate::error::ComposeError;
use crate::note::ComposedNote;

use super::config::{LETTERS, LOWEST_OCTAVE, NOTE_NAMES};
use super::types::PitchClass;

impl PitchClass {
    /// The pitch class of a semitone count, wrapping every octave.
    pub fn new(semitones: u8) -> Self {
        Self(semitones % SEMITONES)
    }

    /// 0 (C) to 11 (B).
    pub fn value(self) -> u8 {
        self.0
    }

    /// This pitch class moved by `semitones`.
    pub fn transposed(self, semitones: i32) -> Self {
        Self((i32::from(self.0) + semitones).rem_euclid(i32::from(SEMITONES)) as u8)
    }

    /// The sharp spelling, such as `C#`.
    pub fn name(self) -> &'static str {
        NOTE_NAMES[usize::from(self.0)]
    }

    /// The pitch class of a MIDI key.
    pub fn of_key(key: u8) -> Self {
        Self::new(key)
    }
}

impl std::str::FromStr for PitchClass {
    type Err = ComposeError;

    /// Reads a letter followed by any number of `#` or `b`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || ComposeError::InvalidNoteName(text.to_owned());
        let mut chars = text.chars();
        let letter = chars.next().ok_or_else(invalid)?.to_ascii_uppercase();
        let natural = LETTERS
            .iter()
            .find(|(name, _)| *name == letter)
            .map(|(_, value)| Self(*value))
            .ok_or_else(invalid)?;
        chars.try_fold(natural, |pitch, accidental| match accidental {
            SHARP => Ok(pitch.transposed(1)),
            FLAT => Ok(pitch.transposed(-1)),
            _ => Err(invalid()),
        })
    }
}

impl TryFrom<String> for PitchClass {
    type Error = ComposeError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<PitchClass> for String {
    fn from(pitch: PitchClass) -> Self {
        pitch.name().to_owned()
    }
}

/// The name of a MIDI key. Key 60 is `C4`.
pub fn note_name(key: u8) -> String {
    let octave = i32::from(key / SEMITONES) + LOWEST_OCTAVE;
    format!("{}{octave}", PitchClass::of_key(key).name())
}

/// The MIDI key of a name such as `F#3`. `B#3` is the same key as `C4`.
pub fn parse_note(text: &str) -> Result<u8, ComposeError> {
    let invalid = || ComposeError::InvalidNoteName(text.to_owned());
    let split = text
        .find(|c: char| c == '-' || c.is_ascii_digit())
        .ok_or_else(invalid)?;
    let (name, octave) = text.split_at(split);
    let octave: i32 = octave.parse().map_err(|_| invalid())?;
    // Spelled from the letter, so accidentals can cross an octave line.
    name.parse::<PitchClass>()?;
    let natural: PitchClass = name.get(..1).ok_or_else(invalid)?.parse()?;
    let shift: i32 = name
        .chars()
        .skip(1)
        .map(|c| if c == SHARP { 1 } else { -1 })
        .sum();
    let key = octave
        .checked_sub(LOWEST_OCTAVE)
        .and_then(|o| o.checked_mul(i32::from(SEMITONES)))
        .and_then(|base| base.checked_add(i32::from(natural.0) + shift))
        .ok_or_else(invalid)?;
    midi_key(key)
}

/// `value` as a MIDI key.
pub(crate) fn midi_key(value: i32) -> Result<u8, ComposeError> {
    u8::try_from(value)
        .ok()
        .filter(|key| *key <= MAX_MIDI_KEY)
        .ok_or(ComposeError::KeyOutOfRange(value))
}

/// `key` moved by `semitones`.
pub fn transpose(key: u8, semitones: i32) -> Result<u8, ComposeError> {
    midi_key(i32::from(key).saturating_add(semitones))
}

/// All notes moved by `semitones`, or an error if any leaves the MIDI range.
pub fn transpose_notes(
    notes: &[ComposedNote],
    semitones: i32,
) -> Result<Vec<ComposedNote>, ComposeError> {
    notes
        .iter()
        .map(|note| {
            Ok(ComposedNote {
                key: transpose(note.key, semitones)?,
                ..*note
            })
        })
        .collect()
}
