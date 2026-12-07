//! Substring search over names.

use crate::types::{EntryId, LibraryIndex, SearchQuery};

impl LibraryIndex {
    /// Up to `limit` audio files containing every query word, prefixes first.
    pub fn search(&self, query: &SearchQuery, limit: usize) -> Vec<EntryId> {
        let query = query.text.trim().to_lowercase();
        if limit == 0 {
            return Vec::new();
        }
        if query.is_empty() {
            return self
                .audio_names
                .iter()
                .take(limit)
                .map(|(id, _)| *id)
                .collect();
        }

        let mut words: Vec<_> = query.split_whitespace().collect();
        words.sort_unstable_by_key(|word| std::cmp::Reverse(word.len()));
        let mut prefixes = Vec::new();
        let mut matches = Vec::new();
        for (id, name) in &self.audio_names {
            if name.starts_with(&query) {
                prefixes.push(*id);
                if prefixes.len() == limit {
                    return prefixes;
                }
            } else if matches.len() < limit && words.iter().all(|word| name.contains(word)) {
                matches.push(*id);
            }
        }
        prefixes.extend(matches.into_iter().take(limit - prefixes.len()));
        prefixes
    }
}
