//! Chord interval tables, name suffixes and numeral spellings.

use super::types::ChordQuality::{self, *};

/// Intervals in semitones above the root, and the chord name suffix.
pub(super) const fn quality_spec(quality: ChordQuality) -> (&'static [u8], &'static str) {
    match quality {
        Major => (&[0, 4, 7], ""),
        Minor => (&[0, 3, 7], "m"),
        Diminished => (&[0, 3, 6], "dim"),
        Augmented => (&[0, 4, 8], "aug"),
        Sus2 => (&[0, 2, 7], "sus2"),
        Sus4 => (&[0, 5, 7], "sus4"),
        Dominant7 => (&[0, 4, 7, 10], "7"),
        Major7 => (&[0, 4, 7, 11], "maj7"),
        Minor7 => (&[0, 3, 7, 10], "m7"),
        MinorMajor7 => (&[0, 3, 7, 11], "mmaj7"),
        HalfDiminished7 => (&[0, 3, 6, 10], "m7b5"),
        Diminished7 => (&[0, 3, 6, 9], "dim7"),
        Dominant9 => (&[0, 4, 7, 10, 14], "9"),
        Major9 => (&[0, 4, 7, 11, 14], "maj9"),
        Minor9 => (&[0, 3, 7, 10, 14], "m9"),
    }
}

/// Roman numerals in lower case, in degree order.
pub(super) const NUMERALS: [&str; 7] = ["i", "ii", "iii", "iv", "v", "vi", "vii"];
pub(super) const NUMERAL_LETTERS: [char; 4] = ['i', 'v', 'I', 'V'];
pub(super) const SEPARATORS: [char; 3] = ['-', ',', '|'];

/// Suffix, quality after an upper case numeral, quality after a lower case one.
pub(super) const SUFFIXES: &[(&str, Option<ChordQuality>, Option<ChordQuality>)] = &[
    ("", Some(Major), Some(Minor)),
    ("7", Some(Dominant7), Some(Minor7)),
    ("maj7", Some(Major7), Some(MinorMajor7)),
    ("9", Some(Dominant9), Some(Minor9)),
    ("maj9", Some(Major9), None),
    ("sus", Some(Sus4), Some(Sus4)),
    ("sus2", Some(Sus2), Some(Sus2)),
    ("sus4", Some(Sus4), Some(Sus4)),
    ("+", Some(Augmented), None),
    ("aug", Some(Augmented), None),
    ("°", None, Some(Diminished)),
    ("o", None, Some(Diminished)),
    ("dim", None, Some(Diminished)),
    ("°7", None, Some(Diminished7)),
    ("o7", None, Some(Diminished7)),
    ("dim7", None, Some(Diminished7)),
    ("ø", None, Some(HalfDiminished7)),
    ("ø7", None, Some(HalfDiminished7)),
    ("m7b5", None, Some(HalfDiminished7)),
];
