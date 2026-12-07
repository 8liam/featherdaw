//! Flattening the tree for a virtualized list.

use crate::types::{ExpandedSet, LibraryIndex, SearchQuery, VisibleRow};

impl LibraryIndex {
    /// Rows to display for the open folders and the search filter.
    pub fn visible_rows(
        &self,
        _expanded: &ExpandedSet,
        _filter: Option<&SearchQuery>,
    ) -> Vec<VisibleRow> {
        // STUB(C): flatten the tree.
        Vec::new()
    }
}
