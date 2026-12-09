//! The scan cache in the config directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::PluginCatalog;
use crate::config::{CACHE_FILE, CACHE_VERSION};

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    catalog: PluginCatalog,
}

/// The cache file path, or `None` without a config directory.
pub(crate) fn cache_path() -> Option<PathBuf> {
    match studio_utils::paths::config_dir() {
        Ok(dir) => Some(dir.join(CACHE_FILE)),
        Err(error) => {
            tracing::warn!(%error, "no plugin cache");
            None
        }
    }
}

/// The cached catalog, empty when missing, unreadable or outdated.
pub(crate) fn load(path: &Path) -> PluginCatalog {
    let Ok(text) = std::fs::read_to_string(path) else {
        return PluginCatalog::default();
    };
    match serde_json::from_str::<CacheFile>(&text) {
        Ok(file) if file.version == CACHE_VERSION => file.catalog,
        Ok(_) => PluginCatalog::default(),
        Err(error) => {
            tracing::warn!(%error, "ignoring the plugin cache");
            PluginCatalog::default()
        }
    }
}

/// Writes the catalog. Failures are logged; the next start scans again.
pub(crate) fn save(path: &Path, catalog: &PluginCatalog) {
    let file = CacheFile {
        version: CACHE_VERSION,
        catalog: catalog.clone(),
    };
    let written = serde_json::to_string_pretty(&file)
        .map_err(|error| error.to_string())
        .and_then(|text| std::fs::write(path, text).map_err(|error| error.to_string()));
    if let Err(error) = written {
        tracing::warn!(%error, "could not write the plugin cache");
    }
}
