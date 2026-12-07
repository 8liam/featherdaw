//! Media errors.

use studio_utils::paths::PathsError;

/// Why audio could not be read or cached.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    /// The file has no audio track.
    #[error("the file has no audio track")]
    NoAudioTrack,
    /// The cache directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// The feature has not been built yet.
    #[error("not implemented yet")]
    NotImplemented,
}
