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

/// Semitones of a minor seventh, major seventh and diminished seventh above
/// the root.
pub(super) const MINOR_SEVENTH: u8 = 10;
pub(super) const MAJOR_SEVENTH: u8 = 11;
pub(super) const DIMINISHED_SEVENTH: u8 = 9;
/// Semitones of a major ninth above the root, folded into one octave.
pub(super) const MAJOR_NINTH_CLASS: u8 = 2;
/// Scale steps from a chord root to its seventh and its ninth.
pub(super) const SEVENTH_STEPS: usize = 6;
pub(super) const NINTH_STEPS: usize = 1;

/// Cost of one semitone between the middle of a voicing and the register
/// center, against one semitone of voice movement. Keeps long progressions
/// from drifting up or down.
pub(super) const REGISTER_WEIGHT: f32 = 0.35;
/// Semitones either side of the register center a voicing may drift freely.
pub(super) const REGISTER_BAND: f32 = 5.0;
/// Extra cost of each semitone past the band.
pub(super) const REGISTER_EDGE_WEIGHT: f32 = 2.0;
/// Velocity share of the top voice, which carries the melody of the chords.
pub(super) const TOP_VOICE_SHARE: f32 = 1.0;
/// Velocity share of the other voices.
pub(super) const INNER_VOICE_SHARE: f32 = 0.88;
/// Sustained chords end this many ticks early so repeated keys retrigger.
pub(super) const RETRIGGER_GAP_TICKS: u64 = 2;

/// Start step, length in steps and velocity share of a chord hit, written for
/// one 4/4 bar and repeated.
pub(super) type ChordHit = (u32, u32, f32);

pub(super) const STAB_HITS: &[ChordHit] = &[(0, 1, 1.0), (3, 1, 0.8), (6, 2, 0.9), (10, 1, 0.85)];
pub(super) const PUMP_HITS: &[ChordHit] = &[(2, 2, 1.0), (6, 2, 0.9), (10, 2, 1.0), (14, 2, 0.9)];
/// Broken chords play one tone per hit, walking up the voicing.
pub(super) const BROKEN_HITS: &[ChordHit] = &[
    (0, 4, 1.0),
    (2, 2, 0.75),
    (4, 4, 0.9),
    (6, 2, 0.75),
    (8, 4, 0.95),
    (10, 2, 0.75),
    (12, 4, 0.9),
    (14, 2, 0.75),
];
/// Register center when no genre is named: E4.
pub(super) const NEUTRAL_CENTER: u8 = 64;
/// Chords sit under the drums and lead: their loudest hit is this share of
/// the genre's peak.
pub(super) const CHORD_PEAK_SHARE: f32 = 0.85;
