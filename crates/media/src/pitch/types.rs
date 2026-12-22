//! Pitch editor types.

use std::sync::Arc;

pub use studio_core::{PitchNote, PitchSettings};

/// The pitch and level of a file at a fixed hop.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchTrack {
    /// Audio frames per second.
    pub sample_rate: u32,
    /// Audio frames per channel.
    pub frames: usize,
    /// Audio frames between two entries.
    pub hop: usize,
    /// Pitch in MIDI keys at each hop, `None` where nothing is sung.
    pub pitch: Vec<Option<f32>>,
    /// RMS level at each hop.
    pub level: Vec<f32>,
}

/// New values for one note; `None` keeps a value.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NoteChange {
    /// See `PitchNote::shift`.
    pub shift: Option<f32>,
    /// See `PitchNote::correction`.
    pub correction: Option<f32>,
    /// See `PitchNote::drift`.
    pub drift: Option<f32>,
    /// See `PitchNote::vibrato`.
    pub vibrato: Option<f32>,
    /// See `PitchNote::formant`.
    pub formant: Option<f32>,
    /// See `PitchNote::gain_db`.
    pub gain_db: Option<f32>,
}

/// A file's pitch and its notes. Cloning is cheap: the track is shared.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchDoc {
    /// Detected pitch and level.
    pub track: Arc<PitchTrack>,
    /// Notes in time order. They never overlap, in the source or the result.
    pub notes: Vec<PitchNote>,
    /// Settings of the whole file.
    pub settings: PitchSettings,
}
