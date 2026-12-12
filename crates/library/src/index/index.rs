//! Building and reading the index.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::config::PATH_SEPARATOR;
use crate::types::{
    EntryId, EntryKind, LibraryEntry, LibraryFolderId, LibraryIndex, ScanBatch, SearchEntry,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Child {
    pub(crate) id: EntryId,
    folder: bool,
    name: Arc<str>,
}

impl Ord for Child {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .folder
            .cmp(&self.folder)
            .then_with(|| natural_cmp(self.name.as_bytes(), other.name.as_bytes()))
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for Child {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn natural_cmp(mut left: &[u8], mut right: &[u8]) -> Ordering {
    while let (Some(&a), Some(&b)) = (left.first(), right.first()) {
        if a.is_ascii_digit() && b.is_ascii_digit() {
            let a_end = left
                .iter()
                .take_while(|digit| digit.is_ascii_digit())
                .count();
            let b_end = right
                .iter()
                .take_while(|digit| digit.is_ascii_digit())
                .count();
            let a_run = &left[..a_end];
            let b_run = &right[..b_end];
            let a_digits = &a_run[a_run.iter().take_while(|&&byte| byte == b'0').count()..];
            let b_digits = &b_run[b_run.iter().take_while(|&&byte| byte == b'0').count()..];
            let order = a_digits
                .len()
                .cmp(&b_digits.len())
                .then_with(|| a_digits.cmp(b_digits))
                .then_with(|| a_end.cmp(&b_end));
            if order != Ordering::Equal {
                return order;
            }
            left = &left[a_end..];
            right = &right[b_end..];
        } else {
            let order = a.cmp(&b);
            if order != Ordering::Equal {
                return order;
            }
            left = &left[1..];
            right = &right[1..];
        }
    }
    left.len().cmp(&right.len())
}

impl LibraryIndex {
    /// Merges one parent-first batch. Scan-local ids are translated to arena ids.
    pub fn apply_batch(&mut self, batch: ScanBatch) {
        let ids = self.scan_ids.entry(batch.folder).or_default();
        for mut entry in batch.entries {
            if ids.contains_key(&entry.id) {
                continue;
            }
            let parent = match entry.parent {
                Some(local) => match ids.get(&local) {
                    Some(&parent) => Some(parent),
                    None => continue,
                },
                None => None,
            };
            let Ok(index) = u32::try_from(self.entries.len()) else {
                break;
            };
            let id = EntryId(index);
            ids.insert(entry.id, id);
            entry.id = id;
            entry.parent = parent;
            let folder = entry.kind == EntryKind::Folder;
            let name: Arc<str> = entry.name.to_lowercase().into();
            if let Some(parent) = parent {
                self.children.entry(parent).or_default().insert(Child {
                    id,
                    folder,
                    name: name.clone(),
                });
            } else {
                self.roots.push(id);
                self.root_folders.insert(id, batch.folder);
            }
            let key: Arc<str> = match parent.and_then(|parent| self.folder_keys.get(&parent)) {
                Some(prefix) => format!("{prefix}{PATH_SEPARATOR}{name}").into(),
                None => name.clone(),
            };
            if folder {
                self.folder_keys.insert(id, key);
                self.folder_paths.insert(entry.path.clone(), id);
            } else {
                self.paths.insert(entry.path.clone(), id);
                self.files.push(SearchEntry {
                    id,
                    name,
                    path: key,
                });
            }
            self.entries.push(entry);
        }
    }

    /// An entry by id.
    pub fn entry(&self, id: EntryId) -> Option<&LibraryEntry> {
        self.entries.get(id.0 as usize)
    }

    /// The file at `path`, if it was scanned.
    pub fn find_path(&self, path: &std::path::Path) -> Option<EntryId> {
        self.paths.get(path).copied()
    }

    /// The file or folder at `path`, if it was scanned.
    pub fn find_entry(&self, path: &std::path::Path) -> Option<EntryId> {
        self.find_path(path)
            .or_else(|| self.folder_paths.get(path).copied())
    }

    /// Folders containing `id`, nearest first. Empty for a root or an unknown id.
    pub fn ancestors(&self, id: EntryId) -> Vec<EntryId> {
        std::iter::successors(self.entry(id).and_then(|entry| entry.parent), |parent| {
            self.entry(*parent).and_then(|entry| entry.parent)
        })
        .collect()
    }

    /// The configuration id for a root row.
    pub fn root_folder(&self, id: EntryId) -> Option<LibraryFolderId> {
        self.root_folders.get(&id).copied()
    }
}
