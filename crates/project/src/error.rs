//! Project layer errors.

use studio_core::EditError;
use studio_utils::paths::PathsError;

/// Why a project operation failed.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// An edit could not be applied.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// The config directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// The feature has not been built yet.
    #[error("not implemented yet")]
    NotImplemented,
}
