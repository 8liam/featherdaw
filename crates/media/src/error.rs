//! Media errors.

use studio_utils::paths::PathsError;

/// Why audio could not be read or cached.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    /// The file has no audio track.
    #[error("the file has no audio track")]
    NoAudioTrack,
    /// The track decoded to nothing usable.
    #[error("the file holds no decodable audio")]
    NoAudio,
    /// The file could not be read or written.
    #[error("file access failed: {0}")]
    Io(#[from] std::io::Error),
    /// The format or codec failed.
    #[error("could not decode the file: {0}")]
    Decode(#[from] symphonia::core::errors::Error),
    /// Sample rate conversion failed.
    #[error("could not resample the audio: {0}")]
    Resample(String),
    /// Peaks could not be serialized.
    #[error("could not encode the peak file: {0}")]
    Encode(#[from] postcard::Error),
    /// The cache directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
}
