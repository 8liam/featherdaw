//! Pitch editing errors.

use super::config::{MAX_FILE_SECONDS, MIN_NOTE_SECONDS};
use crate::edit::AudioEditError;

/// Why a pitch edit failed. The doc is unchanged when it is returned.
#[derive(Debug, thiserror::Error)]
pub enum PitchError {
    /// No note has this index.
    #[error("note {0} does not exist; the audio has {1} notes, counted from 0")]
    NoNote(usize, usize),
    /// The last note has no note after it to join.
    #[error("note {0} is the last one, so there is nothing to join it with")]
    NothingToJoin(usize),
    /// A split point is outside the note or too near its edge.
    #[error(
        "the split must fall inside the note, at least {MIN_NOTE_SECONDS} seconds from its ends"
    )]
    Split,
    /// An edge would cross a neighbour or leave the note too short.
    #[error(
        "note {0} must stay at least {MIN_NOTE_SECONDS} seconds long, and so must the notes that touch it"
    )]
    Stretch(usize),
    /// A setting is out of range.
    #[error("{name} is {value}, outside {min} to {max}")]
    Range {
        /// Setting name.
        name: &'static str,
        /// Requested value.
        value: f32,
        /// Lowest accepted.
        min: f32,
        /// Highest accepted.
        max: f32,
    },
    /// Saved notes belong to other audio, or are damaged.
    #[error("the saved note edits do not fit this audio")]
    Sheet,
    /// The file is too long to edit.
    #[error("the audio is {0:.0} seconds long; the pitch editor takes up to {MAX_FILE_SECONDS}")]
    TooLong(f64),
    /// Reading or writing the audio failed.
    #[error(transparent)]
    Audio(#[from] AudioEditError),
}
