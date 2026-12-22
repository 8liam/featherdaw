//! Audio editing errors.

use std::path::PathBuf;

use crate::error::MediaError;

/// Why an edit, load or save failed. Nothing changed when it is returned.
#[derive(Debug, thiserror::Error)]
pub enum AudioEditError {
    /// A range is empty, reversed or past the end.
    #[error("frames {start}..{end} are not a range inside the {frames} frames of the audio")]
    Range {
        /// First frame.
        start: usize,
        /// Frame after the last.
        end: usize,
        /// Frames in the audio.
        frames: usize,
    },
    /// An insert position is past the end.
    #[error("frame {at} is past the end of the {frames} frames of the audio")]
    Position {
        /// Requested position.
        at: usize,
        /// Frames in the audio.
        frames: usize,
    },
    /// Paste with nothing cut or copied.
    #[error("nothing was cut or copied, so there is nothing to paste")]
    EmptyClipboard,
    /// A gain or level is not a finite number.
    #[error("{0} dB is not a finite level")]
    Level(f32),
    /// Trimming or deleting would leave no audio.
    #[error("the edit would leave no audio")]
    WouldEmpty,
    /// Saving would replace the file the audio came from.
    #[error("{0} is the source file; pass overwrite to replace it")]
    OverwriteSource(PathBuf),
    /// The output exists and must not be replaced.
    #[error("{0} exists already; choose a new file name")]
    OutputExists(PathBuf),
    /// The output is not an absolute .wav path.
    #[error("{0} is not an absolute path to a .wav file")]
    OutputPath(PathBuf),
    /// Nothing to undo or redo.
    #[error("there is nothing to {0}")]
    NoHistory(&'static str),
    /// Decoding or file access failed.
    #[error(transparent)]
    Media(#[from] MediaError),
    /// The WAV writer failed.
    #[error("could not write the WAV file: {0}")]
    Wav(#[from] hound::Error),
}
