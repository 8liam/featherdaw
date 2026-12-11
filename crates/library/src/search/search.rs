//! Case-insensitive search over file names and the folders above them.

use crate::types::{EntryId, LibraryIndex, SearchEntry, SearchQuery};

/// How well a file matched. Lower sorts first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// The name starts with the whole query.
    Prefix,
    /// Every word is in the name.
    Name,
    /// Every word is in the name or in a folder of the path.
    Path,
}

impl SearchQuery {
    /// Lowercase words of the query, longest first so misses are found early.
    fn words(&self) -> Vec<String> {
        let mut words: Vec<_> = self
            .text
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        words.sort_unstable_by_key(|word| std::cmp::Reverse(word.len()));
        words
    }
}

fn rank(entry: &SearchEntry, phrase: &str, words: &[String]) -> Option<Rank> {
    if entry.name.starts_with(phrase) {
        Some(Rank::Prefix)
    } else if words.iter().all(|word| entry.name.contains(word.as_str())) {
        Some(Rank::Name)
    } else if !std::sync::Arc::ptr_eq(&entry.path, &entry.name)
        && words.iter().all(|word| entry.path.contains(word.as_str()))
    {
        Some(Rank::Path)
    } else {
        None
    }
}

impl LibraryIndex {
    /// Up to `limit` files whose name or folders contain every query word.
    /// Name prefixes come first, then name matches, then path matches.
    pub fn search(&self, query: &SearchQuery, limit: usize) -> Vec<EntryId> {
        if limit == 0 {
            return Vec::new();
        }
        let phrase = query.text.trim().to_lowercase();
        if phrase.is_empty() {
            return self.files.iter().take(limit).map(|file| file.id).collect();
        }
        let words = query.words();
        let mut tiers: [Vec<EntryId>; 3] = Default::default();
        for file in &self.files {
            let Some(rank) = rank(file, &phrase, &words) else {
                continue;
            };
            let tier = &mut tiers[rank as usize];
            if tier.len() < limit {
                tier.push(file.id);
            }
            if rank == Rank::Prefix && tier.len() == limit {
                break;
            }
        }
        tiers.into_iter().flatten().take(limit).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::types::{
        AudioFormat, EntryKind, LibraryEntry, LibraryFolderId, LibraryIndex, ScanBatch, SearchQuery,
    };

    fn entry(id: u32, parent: Option<u32>, name: &str, kind: EntryKind) -> LibraryEntry {
        LibraryEntry {
            id: crate::EntryId(id),
            parent: parent.map(crate::EntryId),
            name: name.into(),
            kind,
            path: PathBuf::from(format!("/lib/{id}/{name}")),
        }
    }

    fn index() -> LibraryIndex {
        let audio = EntryKind::Audio(AudioFormat::Wav);
        let mut index = LibraryIndex::default();
        index.apply_batch(ScanBatch {
            folder: LibraryFolderId(0),
            entries: vec![
                entry(0, None, "Packs", EntryKind::Folder),
                entry(1, Some(0), "Drums", EntryKind::Folder),
                entry(2, Some(1), "Kick 01.wav", audio),
                entry(3, Some(1), "Big Kick.wav", audio),
                entry(4, Some(0), "Bass", EntryKind::Folder),
                entry(5, Some(4), "Sub.wav", audio),
                entry(6, Some(0), "Warm Pad.ospreset", EntryKind::Preset),
                entry(7, Some(0), "Night Drive.osp", EntryKind::Project),
            ],
        });
        index
    }

    fn names(index: &LibraryIndex, text: &str) -> Vec<String> {
        let query = SearchQuery { text: text.into() };
        index
            .search(&query, 10)
            .into_iter()
            .filter_map(|id| index.entry(id).map(|entry| entry.name.clone()))
            .collect()
    }

    #[test]
    fn search_ignores_case_and_ranks_prefixes_first() {
        let index = index();
        assert_eq!(names(&index, "KICK"), ["Kick 01.wav", "Big Kick.wav"]);
        assert_eq!(names(&index, "kick big"), ["Big Kick.wav"]);
    }

    #[test]
    fn search_matches_folder_names_in_the_path() {
        let index = index();
        assert_eq!(names(&index, "drums"), ["Kick 01.wav", "Big Kick.wav"]);
        assert_eq!(names(&index, "bass sub"), ["Sub.wav"]);
        assert_eq!(names(&index, "drums/big"), ["Big Kick.wav"]);
        assert_eq!(names(&index, "packs sub"), ["Sub.wav"]);
        assert!(names(&index, "bass kick").is_empty());
    }

    #[test]
    fn search_covers_presets_and_projects() {
        let index = index();
        assert_eq!(names(&index, "warm"), ["Warm Pad.ospreset"]);
        assert_eq!(names(&index, "night"), ["Night Drive.osp"]);
        assert_eq!(names(&index, "").len(), 5);
    }

    #[test]
    fn search_respects_the_limit() {
        let index = index();
        let query = SearchQuery {
            text: "packs".into(),
        };
        assert_eq!(index.search(&query, 2).len(), 2);
        assert!(index.search(&query, 0).is_empty());
    }

    #[test]
    fn find_path_returns_scanned_files_only() {
        let index = index();
        let kick = index.find_path(std::path::Path::new("/lib/2/Kick 01.wav"));
        assert_eq!(kick, Some(crate::EntryId(2)));
        assert_eq!(index.find_path(std::path::Path::new("/lib/1/Drums")), None);
    }

    #[test]
    fn find_entry_returns_files_and_folders() {
        let index = index();
        let drums = std::path::Path::new("/lib/1/Drums");
        assert_eq!(index.find_entry(drums), Some(crate::EntryId(1)));
        let kick = std::path::Path::new("/lib/2/Kick 01.wav");
        assert_eq!(index.find_entry(kick), Some(crate::EntryId(2)));
        assert_eq!(index.find_entry(std::path::Path::new("/nowhere")), None);
    }

    #[test]
    fn ancestors_walk_up_to_the_root() {
        let index = index();
        let ids = |id| index.ancestors(crate::EntryId(id));
        assert_eq!(ids(2), [crate::EntryId(1), crate::EntryId(0)]);
        assert!(ids(0).is_empty());
        assert!(ids(99).is_empty());
    }
}
