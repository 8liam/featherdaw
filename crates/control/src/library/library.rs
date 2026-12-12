//! Loading the library and answering library queries.

use studio_library::{
    EntryKind, LibraryConfig, LibraryIndex, SearchQuery, load_config, scan_folder,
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

/// Answers one library query.
pub fn query_library(library: &Library, query: LibraryQuery) -> Result<Response, ControlError> {
    match query {
        LibraryQuery::Folders => Ok(Response::LibraryFolders {
            folders: library
                .config
                .folders
                .iter()
                .map(|folder| FolderView {
                    name: folder.display_name.clone(),
                    path: folder.path.clone(),
                })
                .collect(),
        }),
        LibraryQuery::Search { text, limit } => Ok(search(library, text, limit)),
        LibraryQuery::Browse { path } => browse(library, &path),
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

fn search(library: &Library, text: String, limit: Option<usize>) -> Response {
    let limit = limit
        .unwrap_or(LIBRARY_SEARCH_LIMIT)
        .min(LIBRARY_SEARCH_LIMIT);
    let ids = library
        .index
        .search(&SearchQuery { text }, limit.saturating_add(1));
    let truncated = ids.len() > limit;
    let entries = ids
        .into_iter()
        .take(limit)
        .filter_map(|id| library.index.entry(id))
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
