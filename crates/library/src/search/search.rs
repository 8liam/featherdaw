//! Substring search over names.

use crate::types::{EntryId, LibraryIndex, SearchQuery};

impl LibraryIndex {
    /// Up to `limit` matching entries, best first.
    pub fn search(&self, _query: &SearchQuery, _limit: usize) -> Vec<EntryId> {
        // STUB(C): match all words and rank prefixes first.
        Vec::new()
    }
}
