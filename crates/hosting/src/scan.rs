//! Scanning every format, reusing cached results for unchanged files.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use studio_host_common::{PluginDescriptor, PluginFormat, modified_secs};
use studio_utils::parallel;

use crate::cache;
use crate::catalog::{CatalogEntry, PluginCatalog};
use crate::child::scan_in_process;
use crate::config::{SCAN_FLAG, SCAN_POLL, SCAN_TIMEOUT};

/// Where plugin files are loaded for scanning.
#[derive(Debug, Clone)]
pub enum ScanMode {
    /// Only read the cache; scan nothing. For a fast start.
    CacheOnly,
    /// Run this binary with `--scan-plugin` per file.
    Child {
        /// The app binary.
        exe: PathBuf,
        /// Scan every file again, ignoring the cache.
        force: bool,
    },
    /// Load plugins into this process. For tests and tools.
    InProcess {
        /// Scan every file again, ignoring the cache.
        force: bool,
    },
}

impl ScanMode {
    fn force(&self) -> bool {
        match self {
            Self::CacheOnly => false,
            Self::Child { force, .. } | Self::InProcess { force } => *force,
        }
    }
}

fn plugin_files() -> Vec<(PluginFormat, PathBuf)> {
    let clap = studio_host_clap::find_plugins(&studio_host_clap::search_paths());
    let vst3 = studio_host_vst3::find_plugins(&studio_host_vst3::search_paths());
    clap.into_iter()
        .map(|path| (PluginFormat::Clap, path))
        .chain(vst3.into_iter().map(|path| (PluginFormat::Vst3, path)))
        .collect()
}

fn scan_child(
    exe: &Path,
    format: PluginFormat,
    path: &Path,
) -> Result<Vec<PluginDescriptor>, String> {
    let out = std::env::temp_dir().join(format!(
        "featherdaw-scan-{}-{}.json",
        std::process::id(),
        modified_secs(path) ^ path.as_os_str().len() as u64
    ));
    let mut child = Command::new(exe)
        .arg(SCAN_FLAG)
        .arg(format.key())
        .arg(path)
        .arg(&out)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("could not start the scanner: {error}"))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > SCAN_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "the plugin took longer than {} seconds to load",
                    SCAN_TIMEOUT.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(SCAN_POLL),
            Err(error) => return Err(error.to_string()),
        }
    };
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    if !status.success() {
        return Err(format!("the plugin crashed the scanner ({status})"));
    }
    let text = text.map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())?
}

fn scan_with(
    mode: &ScanMode,
    files: Vec<(PluginFormat, PathBuf)>,
    cached: &PluginCatalog,
) -> PluginCatalog {
    // Reads the dates of every file in every bundle, which adds up before
    // the first window opens.
    let dates = parallel::map(&files, parallel::all_cores(), |(_, path)| {
        modified_secs(path)
    });
    let mut entries: Vec<CatalogEntry> = files
        .into_iter()
        .zip(dates)
        .filter_map(|((format, path), modified)| {
            let hit = cached.entries.iter().find(|entry| {
                entry.format == format && entry.path == path && entry.modified == modified
            });
            if let Some(hit) = hit.filter(|_| !mode.force()) {
                return Some(hit.clone());
            }
            let result = match mode {
                ScanMode::CacheOnly => return None,
                ScanMode::Child { exe, .. } => scan_child(exe, format, &path),
                ScanMode::InProcess { .. } => scan_in_process(format, &path),
            };
            if let Err(reason) = &result {
                tracing::warn!(path = %path.display(), %reason, "plugin scan failed");
            }
            Some(CatalogEntry {
                format,
                path,
                modified,
                result,
            })
        })
        .collect();
    // Listing Audio Units asks the system without loading any.
    entries.push(CatalogEntry {
        format: PluginFormat::Au,
        path: PathBuf::new(),
        modified: 0,
        result: Ok(studio_host_au::list_plugins()),
    });
    entries.sort_by(|a, b| (a.format, &a.path).cmp(&(b.format, &b.path)));
    PluginCatalog { entries }
}

/// Finds plugins in the standard folders and the `CLAP_PATH` and
/// `VST3_PATH` folders, plus every Audio Unit on macOS. Writes the cache
/// unless `mode` is `CacheOnly`. Blocks: call it off the UI thread, except
/// with `CacheOnly`.
pub fn scan(mode: &ScanMode) -> PluginCatalog {
    let path = cache::cache_path();
    let cached = path.as_deref().map(cache::load).unwrap_or_default();
    let catalog = scan_with(mode, plugin_files(), &cached);
    if !matches!(mode, ScanMode::CacheOnly)
        && let Some(path) = &path
    {
        cache::save(path, &catalog);
    }
    catalog
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test")]
mod tests {
    use super::*;

    #[test]
    fn cache_only_keeps_unchanged_entries_and_drops_unscanned_ones() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept.clap");
        let fresh = dir.path().join("fresh.clap");
        std::fs::write(&kept, b"x").ok();
        std::fs::write(&fresh, b"x").ok();
        let cached = PluginCatalog {
            entries: vec![CatalogEntry {
                format: PluginFormat::Clap,
                path: kept.clone(),
                modified: modified_secs(&kept),
                result: Ok(Vec::new()),
            }],
        };
        let files = vec![
            (PluginFormat::Clap, kept.clone()),
            (PluginFormat::Clap, fresh),
        ];
        let catalog = scan_with(&ScanMode::CacheOnly, files, &cached);
        let clap: Vec<_> = catalog
            .entries
            .iter()
            .filter(|entry| entry.format == PluginFormat::Clap)
            .map(|entry| entry.path.clone())
            .collect();
        assert_eq!(clap, vec![kept]);
    }

    #[test]
    fn a_changed_file_is_scanned_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("broken.clap");
        std::fs::write(&file, b"not a plugin").ok();
        let cached = PluginCatalog {
            entries: vec![CatalogEntry {
                format: PluginFormat::Clap,
                path: file.clone(),
                modified: 0,
                result: Ok(Vec::new()),
            }],
        };
        let mode = ScanMode::InProcess { force: false };
        let catalog = scan_with(&mode, vec![(PluginFormat::Clap, file)], &cached);
        assert!(
            catalog
                .failures()
                .any(|(entry, _)| entry.format == PluginFormat::Clap)
        );
    }
}
