//! Flattening the tree for a virtualized list.

use crate::config::SEARCH_RESULT_LIMIT;
use crate::types::{ExpandedSet, LibraryIndex, SearchQuery, VisibleRow};

impl LibraryIndex {
    /// Rows to display for the open folders and the search filter.
    pub fn visible_rows(
        &self,
        expanded: &ExpandedSet,
        filter: Option<&SearchQuery>,
    ) -> Vec<VisibleRow> {
        if let Some(query) = filter.filter(|query| !query.text.trim().is_empty()) {
            return self
                .search(query, SEARCH_RESULT_LIMIT)
                .into_iter()
                .map(|entry| VisibleRow {
                    entry,
                    depth: 0,
                    expanded: false,
                })
                .collect();
        }

        let mut rows = Vec::new();
        let mut pending: Vec<_> = self.roots.iter().rev().map(|&id| (id, 0u16)).collect();
        while let Some((entry, depth)) = pending.pop() {
            let open = expanded.contains(&entry);
            rows.push(VisibleRow {
                entry,
                depth,
                expanded: open,
            });
            if open && let Some(children) = self.children.get(&entry) {
                pending.extend(
                    children
                        .iter()
                        .rev()
                        .map(|child| (child.id, depth.saturating_add(1))),
                );
            }
        }
        rows
    }
}
