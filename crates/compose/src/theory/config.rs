//! Note names and scale interval tables.

/// Sharp spellings, as the piano roll shows them.
pub(super) const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// Natural letters and their pitch classes.
pub(super) const LETTERS: [(char, u8); 7] = [
    ('C', 0),
    ('D', 2),
    ('E', 4),
    ('F', 5),
    ('G', 7),
    ('A', 9),
    ('B', 11),
];
/// Octave number of MIDI key 0, so key 60 is C4 as in the piano roll.
pub(super) const LOWEST_OCTAVE: i32 = -1;

pub(super) const MAJOR: &[u8] = &[0, 2, 4, 5, 7, 9, 11];
pub(super) const MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 10];
pub(super) const DORIAN: &[u8] = &[0, 2, 3, 5, 7, 9, 10];
pub(super) const PHRYGIAN: &[u8] = &[0, 1, 3, 5, 7, 8, 10];
pub(super) const LYDIAN: &[u8] = &[0, 2, 4, 6, 7, 9, 11];
pub(super) const MIXOLYDIAN: &[u8] = &[0, 2, 4, 5, 7, 9, 10];
pub(super) const LOCRIAN: &[u8] = &[0, 1, 3, 5, 6, 8, 10];
pub(super) const HARMONIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 8, 11];
pub(super) const MELODIC_MINOR: &[u8] = &[0, 2, 3, 5, 7, 9, 11];
pub(super) const MAJOR_PENTATONIC: &[u8] = &[0, 2, 4, 7, 9];
pub(super) const MINOR_PENTATONIC: &[u8] = &[0, 3, 5, 7, 10];
pub(super) const BLUES: &[u8] = &[0, 3, 5, 6, 7, 10];
