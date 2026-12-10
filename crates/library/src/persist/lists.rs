//! `browser-lists.json`: starred and recently used files.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use studio_utils::paths::config_dir;

use super::store::write_atomic;
use crate::config::{LISTS_FILE, LISTS_VERSION, MAX_FAVORITES, MAX_RECENT};
use crate::error::LibraryError;
use crate::types::BrowserLists;

#[derive(Deserialize)]
struct ListsFile {
    version: u32,
    #[serde(default)]
    favorites: Vec<PathBuf>,
    #[serde(default)]
    recent: Vec<PathBuf>,
}

#[derive(Serialize)]
struct ListsFileRef<'a> {
    version: u32,
    favorites: &'a [PathBuf],
    recent: &'a [PathBuf],
}

/// Reads the starred and recent files. A missing file means empty lists.
pub fn load_lists() -> Result<BrowserLists, LibraryError> {
    load_from(&config_dir()?.join(LISTS_FILE))
}

/// Writes the starred and recent files using an atomic replacement.
pub fn save_lists(lists: &BrowserLists) -> Result<(), LibraryError> {
    save_to(&config_dir()?.join(LISTS_FILE), lists)
}

impl BrowserLists {
    /// Whether `path` is starred.
    pub fn is_favorite(&self, path: &Path) -> bool {
        self.favorites.iter().any(|favorite| favorite == path)
    }

    /// Stars or unstars `path`. Returns whether it is starred afterwards.
    pub fn toggle_favorite(&mut self, path: &Path) -> bool {
        if let Some(index) = self.favorites.iter().position(|favorite| favorite == path) {
            self.favorites.remove(index);
            return false;
        }
        if self.favorites.len() >= MAX_FAVORITES {
            self.favorites.remove(0);
        }
        self.favorites.push(path.to_owned());
        true
    }

    /// Moves `path` to the front of the recent list, keeping `MAX_RECENT`.
    /// Returns whether the list changed.
    pub fn push_recent(&mut self, path: &Path) -> bool {
        if self.recent.first().is_some_and(|first| first == path) {
            return false;
        }
        self.recent.retain(|recent| recent != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(MAX_RECENT);
        true
    }

    fn trimmed(mut self) -> Self {
        self.favorites.truncate(MAX_FAVORITES);
        self.recent.truncate(MAX_RECENT);
        self
    }
}

fn load_from(path: &Path) -> Result<BrowserLists, LibraryError> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(BrowserLists::default());
        }
        Err(error) => return Err(LibraryError::io(path, error)),
    };
    let file: ListsFile = serde_json::from_slice(&data)?;
    if file.version != LISTS_VERSION {
        return Err(LibraryError::Version(file.version));
    }
    Ok(BrowserLists {
        favorites: file.favorites,
        recent: file.recent,
    }
    .trimmed())
}

fn save_to(path: &Path, lists: &BrowserLists) -> Result<(), LibraryError> {
    let data = serde_json::to_vec_pretty(&ListsFileRef {
        version: LISTS_VERSION,
        favorites: &lists.favorites,
        recent: &lists.recent,
    })?;
    write_atomic(path, &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_round_trip_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LISTS_FILE);
        assert_eq!(load_from(&path).unwrap(), BrowserLists::default());

        let mut lists = BrowserLists::default();
        assert!(lists.toggle_favorite(Path::new("/a/kick.wav")));
        assert!(lists.toggle_favorite(Path::new("/a/pad.ospreset")));
        assert!(lists.push_recent(Path::new("/a/snare.wav")));
        save_to(&path, &lists).unwrap();
        assert_eq!(load_from(&path).unwrap(), lists);

        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["version"], LISTS_VERSION);
        assert_eq!(json["favorites"][1], "/a/pad.ospreset");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn toggling_a_favorite_twice_removes_it() {
        let mut lists = BrowserLists::default();
        let path = Path::new("/a/kick.wav");
        assert!(lists.toggle_favorite(path));
        assert!(lists.is_favorite(path));
        assert!(!lists.toggle_favorite(path));
        assert!(!lists.is_favorite(path));
    }

    #[test]
    fn recent_moves_repeats_to_the_front_and_keeps_twenty() {
        let mut lists = BrowserLists::default();
        for index in 0..25 {
            lists.push_recent(&PathBuf::from(format!("/s/{index}.wav")));
        }
        assert_eq!(lists.recent.len(), MAX_RECENT);
        assert_eq!(lists.recent[0], Path::new("/s/24.wav"));
        assert!(!lists.push_recent(Path::new("/s/24.wav")));
        assert!(lists.push_recent(Path::new("/s/10.wav")));
        assert_eq!(lists.recent[0], Path::new("/s/10.wav"));
        assert_eq!(lists.recent[1], Path::new("/s/24.wav"));
        assert_eq!(lists.recent.len(), MAX_RECENT);
    }

    #[test]
    fn loading_trims_oversized_lists_and_rejects_other_versions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LISTS_FILE);
        let recent: Vec<String> = (0..30).map(|index| format!("/s/{index}.wav")).collect();
        let json = serde_json::json!({ "version": LISTS_VERSION, "recent": recent });
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        let lists = load_from(&path).unwrap();
        assert_eq!(lists.recent.len(), MAX_RECENT);
        assert!(lists.favorites.is_empty());

        fs::write(&path, br#"{"version": 99}"#).unwrap();
        assert!(matches!(load_from(&path), Err(LibraryError::Version(99))));
    }
}
