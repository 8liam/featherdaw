//! Library errors.

use studio_utils::paths::PathsError;

/// Why a library operation failed.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    /// The config directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// The feature has not been built yet.
    #[error("not implemented yet")]
    NotImplemented,
}
