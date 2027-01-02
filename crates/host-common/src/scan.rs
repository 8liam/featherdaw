//! Finding plugin files on disk.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::config::MAX_SCAN_DEPTH;

/// Why a plugin file could not be scanned or loaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{path}: {reason}")]
pub struct ScanError {
    /// The plugin file.
    pub path: PathBuf,
    /// What went wrong.
    pub reason: String,
}

impl ScanError {
    /// An error about `path`.
    pub fn new(path: &Path, reason: impl Into<String>) -> Self {
        Self {
            path: path.to_path_buf(),
            reason: reason.into(),
        }
    }
}

/// The folders listed in the environment variable `var`, separated like
/// `PATH`, followed by `defaults`.
pub fn search_paths(var: &str, defaults: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::env::var_os(var)
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    for path in defaults {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// Every file or bundle folder under `roots` whose extension is `extension`,
/// sorted. Bundles are not searched inside. Missing roots are skipped.
pub fn find_bundles(roots: &[PathBuf], extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for root in roots {
        if has_extension(root, extension) {
            found.push(root.clone());
        } else {
            walk(root, extension, 0, &mut found);
        }
    }
    found.sort();
    found.dedup();
    found
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

fn walk(dir: &Path, extension: &str, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if has_extension(&path, extension) {
            found.push(path);
        } else if path.is_dir() {
            walk(&path, extension, depth + 1, found);
        }
    }
}

/// Newest modification time of a plugin file, or of any file inside a bundle
/// folder, in seconds since 1970. Changes when the plugin is updated.
pub fn modified_secs(path: &Path) -> u64 {
    fn newest(path: &Path, depth: usize) -> u64 {
        let about = std::fs::metadata(path).ok();
        let own = about
            .as_ref()
            .and_then(|about| about.modified().ok())
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        if depth > MAX_SCAN_DEPTH || !about.is_some_and(|about| about.is_dir()) {
            return own;
        }
        std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| newest(&entry.path(), depth + 1))
                    .fold(own, u64::max)
            })
            .unwrap_or(own)
    }
    newest(path, 0)
}

/// `name` under the user's home folder, when there is one.
pub fn home_join(name: &str) -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home: OsString| PathBuf::from(home).join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundles_are_found_but_not_entered() {
        let dir = tempfile::tempdir().ok();
        let Some(dir) = dir else { return };
        let bundle = dir.path().join("vendor/a.clap/Contents/MacOS");
        assert!(std::fs::create_dir_all(&bundle).is_ok());
        assert!(std::fs::write(bundle.join("inner.clap"), b"x").is_ok());
        assert!(std::fs::write(dir.path().join("b.CLAP"), b"x").is_ok());
        assert!(std::fs::write(dir.path().join("c.txt"), b"x").is_ok());
        let found = find_bundles(&[dir.path().to_path_buf()], "clap");
        let names: Vec<_> = found
            .iter()
            .filter_map(|p| p.file_name()?.to_str().map(str::to_owned))
            .collect();
        assert_eq!(names, ["b.CLAP", "a.clap"]);
        assert!(modified_secs(&found[1]) > 0);
    }
}
