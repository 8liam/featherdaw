//! The recent projects list survives a restart and File > Open recent >
//! Clear list empties it. Runs in its own process, so no other test writes the
//! settings file at the same time.

#![allow(clippy::unwrap_used, reason = "test")]

#[path = "../src/utils/recent/mod.rs"]
mod recent;

use std::path::{Path, PathBuf};

use studio_project::config::RECENT_FILES_LIMIT;
use studio_project::{load_settings, save_settings};

#[test]
fn the_list_keeps_the_last_ten_and_clearing_persists() {
    studio_utils::paths::isolate_config_dir();
    let mine: Vec<PathBuf> = (0..RECENT_FILES_LIMIT + 2)
        .map(|index| PathBuf::from(format!("/songs/song-{index}.osp")))
        .collect();
    for path in &mine {
        let mut settings = load_settings().unwrap();
        settings.remember_project(path.clone());
        save_settings(&settings).unwrap();
    }
    let kept = load_settings().unwrap().recent_files;
    let newest: Vec<PathBuf> = mine
        .iter()
        .rev()
        .take(RECENT_FILES_LIMIT)
        .cloned()
        .collect();
    assert_eq!(kept, newest);
    let entries = recent::recent_entries(&kept, Path::exists);
    assert_eq!(entries.len(), RECENT_FILES_LIMIT);
    assert_eq!(entries[0].name, "song-11.osp");
    assert!(entries.iter().all(|entry| !entry.available));
    recent::clear_recent_files().unwrap();
    assert!(load_settings().unwrap().recent_files.is_empty());
}
