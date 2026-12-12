//! Crate-wide limits and defaults.

/// Raises a note or numeral a semitone.
pub const SHARP: char = '#';
/// Lowers a note or numeral a semitone.
pub const FLAT: char = 'b';
/// Highest MIDI key.
pub const MAX_MIDI_KEY: u8 = 127;
/// Semitones in an octave.
pub const SEMITONES: u8 = 12;
/// Longest span, in steps, that one call may fill.
pub const MAX_STEPS: u32 = 4096;
/// Most chords one call accepts.
pub const MAX_CHORDS: usize = 64;
/// Velocity of generated notes when the caller gives none.
pub const DEFAULT_VELOCITY: f32 = 0.78;
/// Lowest key of the default chord range (C3).
pub const DEFAULT_CHORD_LOW: u8 = 48;
/// Highest key of the default chord range (C6).
pub const DEFAULT_CHORD_HIGH: u8 = 84;
