//! Walks a library folder.

use std::ffi::OsStr;

use walkdir::{DirEntry, WalkDir};

use crate::config::{AUDIO_EXTENSIONS, PROJECT_EXTENSIONS, SCAN_BATCH_SIZE};
use crate::error::LibraryError;
use crate::presets::EXTENSION as PRESET_EXTENSION;
use crate::types::{EntryId, EntryKind, LibraryEntry, LibraryFolder, ScanBatch, ScanSummary};

/// Scans a folder, passing batches to `sink`. Blocking.
pub fn scan_folder(
    folder: &LibraryFolder,
    sink: &mut dyn FnMut(ScanBatch),
) -> Result<ScanSummary, LibraryError> {
    Ok(folder
        .scan_until(
            || false,
            |batch| {
                sink(batch);
                true
            },
        )?
        .unwrap_or_default())
}

impl LibraryFolder {
    /// The configured root stays visible even when empty or temporarily offline.
    pub fn root_entry(&self) -> LibraryEntry {
        LibraryEntry {
            id: EntryId(0),
            parent: None,
            name: self.display_name.clone(),
            kind: EntryKind::Folder,
            path: self.path.clone(),
        }
    }

    /// Scans until finished, cancelled, or the batch sink disconnects.
    pub fn scan_until(
        &self,
        cancelled: impl Fn() -> bool,
        mut sink: impl FnMut(ScanBatch) -> bool,
    ) -> Result<Option<ScanSummary>, LibraryError> {
        let metadata = self
            .path
            .symlink_metadata()
            .map_err(|error| LibraryError::io(&self.path, error))?;
        if !metadata.is_dir() {
            return Err(LibraryError::NotDirectory(self.path.clone()));
        }

        let mut summary = ScanSummary::default();
        let mut batch = Vec::with_capacity(SCAN_BATCH_SIZE);
        // WalkDir is depth-first. Keep directories pending until a descendant
        // contains audio, so empty branches never enter the UI index.
        let mut parents = vec![(EntryId(0), Some(self.root_entry()))];
        let mut next_id = 1;
        let walker = WalkDir::new(&self.path).follow_links(false).min_depth(1);
        for item in walker.into_iter().filter_entry(visible) {
            if cancelled() {
                return Ok(None);
            }
            let entry = match item {
                Ok(entry) => entry,
                Err(error) => {
                    summary.errors += 1;
                    tracing::warn!(%error, "could not scan library entry");
                    continue;
                }
            };
            parents.truncate(entry.depth());
            let Some(&(parent, _)) = parents.last() else {
                continue;
            };
            let kind = if entry.file_type().is_dir() {
                EntryKind::Folder
            } else if entry.file_type().is_file() {
                let Some(extension) = entry.path().extension().and_then(OsStr::to_str) else {
                    continue;
                };
                if extension.eq_ignore_ascii_case(PRESET_EXTENSION) {
                    EntryKind::Preset
                } else if PROJECT_EXTENSIONS
                    .iter()
                    .any(|known| extension.eq_ignore_ascii_case(known))
                {
                    EntryKind::Project
                } else if let Some((_, format)) = AUDIO_EXTENSIONS.iter().find(|(extensions, _)| {
                    extensions
                        .iter()
                        .any(|known| extension.eq_ignore_ascii_case(known))
                }) {
                    EntryKind::Audio(*format)
                } else {
                    continue;
                }
            } else {
                continue;
            };
            let id = EntryId(next_id);
            next_id += 1;
            let record = LibraryEntry {
                id,
                parent: Some(parent),
                name: entry.file_name().to_string_lossy().into(),
                path: entry.into_path(),
                kind,
            };
            if kind == EntryKind::Folder {
                parents.push((id, Some(record)));
                continue;
            }

            for folder in parents.iter_mut().filter_map(|(_, entry)| entry.take()) {
                summary.folders += 1;
                if !self.push(&mut batch, folder, &mut sink) {
                    return Ok(None);
                }
            }
            summary.files += 1;
            if !self.push(&mut batch, record, &mut sink) {
                return Ok(None);
            }
        }
        if !batch.is_empty()
            && !sink(ScanBatch {
                folder: self.id,
                entries: batch,
            })
        {
            return Ok(None);
        }
        Ok(Some(summary))
    }

    fn push(
        &self,
        batch: &mut Vec<LibraryEntry>,
        entry: LibraryEntry,
        sink: &mut impl FnMut(ScanBatch) -> bool,
    ) -> bool {
        batch.push(entry);
        batch.len() < SCAN_BATCH_SIZE
            || sink(ScanBatch {
                folder: self.id,
                entries: std::mem::replace(batch, Vec::with_capacity(SCAN_BATCH_SIZE)),
            })
    }
}

fn visible(entry: &DirEntry) -> bool {
    !entry.file_name().as_encoded_bytes().starts_with(b".")
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
