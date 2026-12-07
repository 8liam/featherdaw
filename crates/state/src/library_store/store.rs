//! Folder management and scanning.

use std::path::PathBuf;

use gpui::Context;
use studio_library::{LibraryFolder, LibraryFolderId, LibraryIndex};

use super::types::LibraryStore;
use crate::error::StateError;
use crate::types::ScanProgress;

impl LibraryStore {
    /// An empty store.
    pub fn new(_cx: &mut Context<Self>) -> Self {
        // STUB(C): load the config and start scanning.
        Self {
            folders: Vec::new(),
            index: LibraryIndex::default(),
            progress: ScanProgress::Idle,
        }
    }

    /// Folders in browser order.
    pub fn folders(&self) -> &[LibraryFolder] {
        &self.folders
    }

    /// Adds a folder, persists the list and starts a scan.
    pub fn add_folder(
        &mut self,
        _path: PathBuf,
        _cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        // STUB(C): validate, save and scan.
        Err(StateError::NotImplemented)
    }

    /// Removes a folder from the browser.
    pub fn remove_folder(&mut self, _id: LibraryFolderId, _cx: &mut Context<Self>) {
        // STUB(C): drop the folder and its entries.
    }

    /// Scans every folder again.
    pub fn rescan(&mut self, _cx: &mut Context<Self>) {
        // STUB(C): rebuild the index in the background.
    }

    /// The scanned entries.
    pub fn index(&self) -> &LibraryIndex {
        &self.index
    }

    /// State of the current scan.
    pub fn scan_progress(&self) -> ScanProgress {
        self.progress
    }
}
