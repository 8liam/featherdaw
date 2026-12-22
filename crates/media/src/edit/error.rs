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
    /// Loudness needs a longer or louder range.
    #[error("the range is silent or shorter than 400 ms, so its loudness cannot be measured")]
    NoLoudness,
    /// Noise reduction before a noise profile was learned.
    #[error("learn the noise from a range that holds only noise first")]
    NoNoiseProfile,
    /// The range to learn noise from is too short.
    #[error("the noise range has {frames} frames; at least {needed} are needed")]
    NoiseTooShort {
        /// Frames in the range.
        frames: usize,
        /// Fewest frames that work.
        needed: usize,
    },
    /// A noise reduction amount outside 0 to 1.
    #[error("the noise reduction amount {0} is not between 0 and 1")]
    NoiseAmount(f32),
    /// A loop crossfade that does not fit.
    #[error(
        "a crossfade of {fade} frames does not fit: it needs 1 to {longest} frames for this loop"
    )]
    LoopFade {
        /// Requested crossfade.
        fade: usize,
        /// Longest that fits.
        longest: usize,
    },
    /// Every numbered name for the edited copy is taken.
    #[error("no free file name for an edited copy in {0}")]
    NoFreeName(PathBuf),
    /// Mid and side need two channels.
    #[error("mid and side need stereo audio; this has {0} channel(s)")]
    NotStereo(u16),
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
