//! Building and reading the index.

use crate::types::{EntryId, LibraryEntry, LibraryIndex, ScanBatch};

impl LibraryIndex {
    /// Merges a scan batch.
    pub fn apply_batch(&mut self, _batch: ScanBatch) {
        // STUB(C): insert entries and keep children sorted.
    }

    /// An entry by id.
    pub fn entry(&self, id: EntryId) -> Option<&LibraryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }
}
