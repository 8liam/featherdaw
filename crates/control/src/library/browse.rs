//! Listing one folder inside the library.

use std::fs;
use std::path::{Path, PathBuf};

use super::config::HIDDEN_PREFIX;
use super::types::Library;
use crate::apply::{check_patch_path, check_sample_path};
use crate::error::ControlError;
use crate::view::{EntryKindView, EntryView, Response};

fn canonical(path: &Path) -> Result<PathBuf, ControlError> {
    fs::canonicalize(path).map_err(|source| ControlError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Lists subfolders, audio files and Atlas patches (.sfz, .sf2) of `path`, which must be inside one of
/// the library folders. Folders come first, each group sorted by name.
pub(super) fn browse(library: &Library, path: &Path) -> Result<Response, ControlError> {
    let folder = canonical(path)?;
    let inside = library
        .config
        .folders
        .iter()
        .filter_map(|root| fs::canonicalize(&root.path).ok())
        .any(|root| folder.starts_with(root));
    if !inside {
        return Err(ControlError::OutsideLibrary(path.to_path_buf()));
    }
    let read = fs::read_dir(&folder).map_err(|source| ControlError::Io {
        path: folder.clone(),
        source,
    })?;
    let mut entries: Vec<EntryView> = read
        .filter_map(Result::ok)
        .filter_map(|item| entry_of(&item.path()))
        .collect();
    entries.sort_by(|a, b| {
        (a.kind != EntryKindView::Folder, &a.name).cmp(&(b.kind != EntryKindView::Folder, &b.name))
    });
    Ok(Response::LibraryEntries {
        entries,
        truncated: false,
    })
}

fn entry_of(path: &Path) -> Option<EntryView> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    if name.starts_with(HIDDEN_PREFIX) {
        return None;
    }
    let kind = if path.is_dir() {
        EntryKindView::Folder
    } else if check_sample_path(path).is_ok() {
        EntryKindView::Audio
    } else if check_patch_path(path).is_ok() {
        EntryKindView::Patch
    } else {
        return None;
    };
    Some(EntryView {
        name,
        path: path.to_path_buf(),
        kind,
    })
}
