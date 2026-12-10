//! The recent projects list in the settings file. Self-contained, so the
//! persistence test in `tests/recent_files.rs` can run it in its own process.

mod types;

use std::path::{Path, PathBuf};

use studio_project::{ProjectError, load_settings, save_settings};

pub(crate) use types::RecentEntry;

/// Menu entries for the recent projects, most recent first. A project that is
/// gone from disk stays listed but cannot be chosen.
pub(crate) fn recent_entries(
    paths: &[PathBuf],
    exists: impl Fn(&Path) -> bool,
) -> Vec<RecentEntry> {
    paths
        .iter()
        .take(studio_project::config::RECENT_FILES_LIMIT)
        .map(|path| RecentEntry {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            available: exists(path),
        })
        .collect()
}

/// Empties the recent projects list in the settings file.
pub(crate) fn clear_recent_files() -> Result<(), ProjectError> {
    let mut settings = load_settings()?;
    settings.recent_files.clear();
    save_settings(&settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_projects_are_listed_but_not_available() {
        let paths = [
            PathBuf::from("/songs/here.osp"),
            PathBuf::from("/songs/gone.osp"),
        ];
        let entries = recent_entries(&paths, |path| path.ends_with("here.osp"));
        assert_eq!(
            entries,
            [
                RecentEntry {
                    name: "here.osp".into(),
                    available: true
                },
                RecentEntry {
                    name: "gone.osp".into(),
                    available: false
                },
            ]
        );
    }
}
