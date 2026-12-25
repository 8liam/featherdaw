//! Loading the library and answering library queries.

use studio_library::{
    EntryKind, LibraryConfig, LibraryFolder, LibraryIndex, SearchQuery, load_config, scan_folder,
};

use super::browse::browse;
use super::types::{Library, LibraryQuery};
use crate::apply::check_sample_path;
use crate::config::LIBRARY_SEARCH_LIMIT;
use crate::error::ControlError;
use crate::view::{EntryKindView, EntryView, FolderView, Response, SampleInfoView};

impl Library {
    /// Reads the saved folder list and scans every folder. Blocking; a large
    /// library takes seconds.
    pub fn load() -> Result<Self, ControlError> {
        Ok(Self::scan(load_config()?))
    }

    /// Scans the folders of `config`. A folder that fails to scan is logged
    /// and left out of the index.
    pub fn scan(config: LibraryConfig) -> Self {
        let mut index = LibraryIndex::default();
        for folder in &config.folders {
            if let Err(error) = scan_folder(folder, &mut |batch| index.apply_batch(batch)) {
                tracing::warn!(%error, path = %folder.path.display(), "library folder scan failed");
            }
        }
        Self { config, index }
    }
}

/// Answers one library query from the user's folders and their scanned index.
pub fn query_library(
    folders: &[LibraryFolder],
    index: &LibraryIndex,
    query: LibraryQuery,
) -> Result<Response, ControlError> {
    match query {
        LibraryQuery::Folders => Ok(Response::LibraryFolders {
            folders: folders
                .iter()
                .map(|folder| FolderView {
                    name: folder.display_name.clone(),
                    path: folder.path.clone(),
                })
                .collect(),
        }),
        LibraryQuery::Search { text, limit } => Ok(search(index, text, limit)),
        LibraryQuery::Browse { path } => browse(folders, &path),
        LibraryQuery::SampleInfo { path } => {
            check_sample_path(&path)?;
            let info = studio_media::probe_info(&path)?;
            Ok(Response::SampleInfo(SampleInfoView {
                path,
                format: info.format,
                channels: info.channels,
                sample_rate: info.sample_rate,
                duration_secs: info.duration_secs,
            }))
        }
    }
}

fn search(index: &LibraryIndex, text: String, limit: Option<usize>) -> Response {
    let limit = limit
        .unwrap_or(LIBRARY_SEARCH_LIMIT)
        .min(LIBRARY_SEARCH_LIMIT);
    let ids = index.search(&SearchQuery { text }, limit.saturating_add(1));
    let truncated = ids.len() > limit;
    let entries = ids
        .into_iter()
        .take(limit)
        .filter_map(|id| index.entry(id))
        .map(|entry| EntryView {
            name: entry.name.clone(),
            path: entry.path.clone(),
            kind: kind_of(entry.kind),
        })
        .collect();
    Response::LibraryEntries { entries, truncated }
}

fn kind_of(kind: EntryKind) -> EntryKindView {
    match kind {
        EntryKind::Folder => EntryKindView::Folder,
        EntryKind::Audio(_) => EntryKindView::Audio,
        EntryKind::Preset => EntryKindView::Preset,
        EntryKind::Project => EntryKindView::Project,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Instant;

    use studio_library::{AudioFormat, EntryId, LibraryEntry, LibraryFolderId, ScanBatch};

    use super::*;

    const FOLDERS: u32 = 500;
    const FILES_PER_FOLDER: u32 = 100;
    const RUNS: usize = 9;

    fn index() -> LibraryIndex {
        let mut entries = Vec::new();
        for folder in 0..FOLDERS {
            let parent = EntryId(folder * (FILES_PER_FOLDER + 1));
            let path = PathBuf::from(format!("/Samples/Packs/Vendor {folder:03}/Drum loops"));
            entries.push(LibraryEntry {
                id: parent,
                parent: None,
                name: format!("Vendor {folder:03}"),
                kind: EntryKind::Folder,
                path: path.clone(),
            });
            for file in 0..FILES_PER_FOLDER {
                let name = format!("Kick {folder:03} {file:02} 120 bpm.wav");
                entries.push(LibraryEntry {
                    id: EntryId(parent.0 + 1 + file),
                    parent: Some(parent),
                    path: path.join(&name),
                    name,
                    kind: EntryKind::Audio(AudioFormat::Wav),
                });
            }
        }
        let mut index = LibraryIndex::default();
        index.apply_batch(ScanBatch {
            folder: LibraryFolderId(0),
            entries,
        });
        index
    }

    /// UI-thread time of a live library query over 50,000 files, with and
    /// without copying the index first as the app did.
    /// `cargo test -p studio-control --release --lib library_query_timing -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing harness"]
    fn library_query_timing() {
        let index = index();
        let median = |work: &dyn Fn()| {
            let mut times: Vec<f64> = (0..RUNS)
                .map(|_| {
                    let started = Instant::now();
                    work();
                    started.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            times.sort_by(f64::total_cmp);
            times[RUNS / 2]
        };
        let queries = [
            LibraryQuery::Folders,
            LibraryQuery::Search {
                text: "kick 123".into(),
                limit: None,
            },
        ];
        for query in queries {
            let run = |index: &LibraryIndex| {
                let answer = query_library(&[], index, query.clone());
                assert!(std::hint::black_box(answer).is_ok());
            };
            let copied = median(&|| run(&index.clone()));
            let borrowed = median(&|| run(&index));
            println!("{query:?}: copied {copied:.3} ms | borrowed {borrowed:.3} ms");
        }
    }
}
