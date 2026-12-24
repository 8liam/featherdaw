//! Analysis errors.

use std::path::PathBuf;

use studio_media::MediaError;
use studio_utils::paths::PathsError;

/// Why a file could not be analyzed or cached.
#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    /// The audio could not be decoded.
    #[error("could not decode the audio: {0}")]
    Media(#[from] MediaError),
    /// The input holds no samples.
    #[error("the audio is empty")]
    Empty,
    /// The sample rate is zero.
    #[error("the sample rate is zero")]
    InvalidSampleRate,
    /// The FFT rejected its buffers.
    #[error("the spectrum could not be computed: {0}")]
    Fft(String),
    /// A picture could not be written as PNG.
    #[error("the picture could not be encoded: {0}")]
    Picture(String),
    /// A file or folder could not be read or written.
    #[error("file access failed for {path}: {source}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// A cache entry could not be encoded or decoded.
    #[error("could not encode the analysis cache: {0}")]
    Json(#[from] serde_json::Error),
    /// The cache directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
}

impl AnalysisError {
    /// Wraps an I/O error with the path it concerns.
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> AnalysisError {
        AnalysisError::Io {
            path: path.into(),
            source,
        }
    }
}
