//! Walks a library folder.

use crate::error::LibraryError;
use crate::types::{LibraryFolder, ScanBatch, ScanSummary};

/// Scans a folder, passing batches to `sink`. Blocking.
pub fn scan_folder(
    _folder: &LibraryFolder,
    _sink: &mut dyn FnMut(ScanBatch),
) -> Result<ScanSummary, LibraryError> {
    // STUB(C): walk with walkdir and emit batches.
    Err(LibraryError::NotImplemented)
}
