//! Library errors.

use std::path::PathBuf;

use studio_utils::paths::PathsError;

/// Why a library operation failed.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    /// The config directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// A filesystem operation failed.
    #[error("{path}: {source}")]
    Io {
        /// File or folder involved.
        path: PathBuf,
        /// Filesystem error.
        source: std::io::Error,
    },
    /// The folder list could not be decoded or encoded.
    #[error("invalid library config: {0}")]
    Json(#[from] serde_json::Error),
    /// The config uses a different format.
    #[error("unsupported library config version {0}")]
    Version(u32),
    /// The configured list cannot hold more folders.
    #[error(
        "the browser supports up to {} library folders",
        crate::config::MAX_LIBRARY_FOLDERS
    )]
    FolderLimit,
    /// The path exists but is not a directory.
    #[error("{0} is not a folder")]
    NotDirectory(PathBuf),
    /// The file has already been added or belongs to a configured root.
    #[error("Already in the browser: {0}")]
    AlreadyInLibrary(PathBuf),
    /// Several configured folders have the same id.
    #[error("duplicate library folder id {0}")]
    DuplicateFolderId(u32),
    /// The existing folder list could not be read.
    #[error("could not open the library config: {0}")]
    ConfigUnavailable(String),
}

impl LibraryError {
    pub(crate) fn io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }
}
