//! Note detection options and results.

use super::config::{DEFAULT_CHORD_VOICES, DEFAULT_MIN_NOTE_SECS};
use crate::slices::config::DEFAULT_SENSITIVITY;

/// How one voice is turned into notes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MelodicOptions {
    /// Shorter notes are left out, in seconds.
    pub min_note_secs: f64,
    /// Keep the movement of the pitch inside each note.
    pub bends: bool,
}

impl Default for MelodicOptions {
    fn default() -> Self {
        Self {
            min_note_secs: DEFAULT_MIN_NOTE_SECS,
            bends: false,
        }
    }
}

/// How chords are turned into notes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordOptions {
    /// Most notes at once, the strongest.
    pub voices: usize,
    /// Shorter chords join the one before, in seconds.
    pub min_note_secs: f64,
    /// 0 splits only at the strongest onsets, 1 also at the faintest.
    pub sensitivity: f32,
}

impl Default for ChordOptions {
    fn default() -> Self {
        Self {
            voices: DEFAULT_CHORD_VOICES,
            min_note_secs: DEFAULT_MIN_NOTE_SECS,
            sensitivity: DEFAULT_SENSITIVITY,
        }
    }
}

/// How a drum loop is turned into hits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumOptions {
    /// 0 keeps only the strongest hits, 1 also the faintest.
    pub sensitivity: f32,
}

impl Default for DrumOptions {
    fn default() -> Self {
        Self {
            sensitivity: DEFAULT_SENSITIVITY,
        }
    }
}

/// The drum a hit sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrumPart {
    /// Most of the energy is low.
    Kick,
    /// Noise with a body: snares, claps and rims.
    Snare,
    /// Nearly all of the energy is high.
    Hat,
}

impl DrumPart {
    /// Every part, lowest first.
    pub const ALL: [Self; 3] = [Self::Kick, Self::Snare, Self::Hat];
}

/// One drum hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumHit {
    /// Frame it starts on.
    pub start: usize,
    /// What it sounds like.
    pub part: DrumPart,
    /// 0 to 1, against the loudest hit of the part.
    pub velocity: f32,
}
