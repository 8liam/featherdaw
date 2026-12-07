//! Library store types.

use studio_library::{LibraryFolder, LibraryIndex};

use crate::types::ScanProgress;

/// Owns the folder list and the scanned index.
pub struct LibraryStore {
    pub(crate) folders: Vec<LibraryFolder>,
    pub(crate) index: LibraryIndex,
    pub(crate) progress: ScanProgress,
}
