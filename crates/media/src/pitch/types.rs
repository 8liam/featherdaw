//! Pitch editor types.

use std::sync::Arc;

use studio_core::Scale;

use super::config::TRANSITION_MS_DEFAULT;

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

/// One sung note and the edits made to it. Positions are audio frames.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchNote {
    /// First frame in the source.
    pub start: usize,
    /// Frame after the last in the source.
    pub end: usize,
    /// Detected pitch centre in MIDI keys.
    pub center: f32,
    /// First frame in the result.
    pub out_start: usize,
    /// Frame after the last in the result.
    pub out_end: usize,
    /// Semitones the note was moved by hand.
    pub shift: f32,
    /// Share of the way to the nearest scale note the centre is pulled, 0
    /// to 1. `None` follows `PitchSettings::correction`.
    pub correction: Option<f32>,
    /// Slow pitch movement kept: 0 none, 1 as sung, up to 2.
    pub drift: f32,
    /// Fast pitch movement kept: 0 none, 1 as sung, up to 2.
    pub vibrato: f32,
    /// Formant shift in semitones; 0 keeps the voice's size.
    pub formant: f32,
    /// Level change in dB.
    pub gain_db: f32,
}

/// Settings of the whole file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchSettings {
    /// Notes the correction pulls to.
    pub scale: Scale,
    /// Correction of notes without their own, 0 to 1.
    pub correction: f32,
    /// Glide between touching notes, in milliseconds.
    pub transition_ms: f32,
}

impl Default for PitchSettings {
    fn default() -> Self {
        Self {
            scale: Scale::default(),
            correction: 0.0,
            transition_ms: TRANSITION_MS_DEFAULT,
        }
    }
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
