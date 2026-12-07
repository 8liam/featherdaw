//! State layer errors.

use studio_core::{EditError, EngineSendError};
use studio_engine::EngineError;
use studio_library::LibraryError;
use studio_media::MediaError;
use studio_project::ProjectError;
use studio_utils::paths::PathsError;

/// Why a store operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StateError {
    /// An edit could not be applied.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// The engine did not accept a command.
    #[error(transparent)]
    Send(#[from] EngineSendError),
    /// The audio engine failed.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// The library failed.
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// Audio could not be read.
    #[error(transparent)]
    Media(#[from] MediaError),
    /// The project layer failed.
    #[error(transparent)]
    Project(#[from] ProjectError),
    /// An app directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// Save was asked for without a path.
    #[error("the project has no file path yet")]
    NoPath,
    /// The feature has not been built yet.
    #[error("not implemented yet")]
    NotImplemented,
}
