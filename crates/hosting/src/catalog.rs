//! What a scan found.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use studio_host_common::{PluginDescriptor, PluginFormat};

/// One plugin file and what scanning it gave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    /// Format the file was scanned as.
    pub format: PluginFormat,
    /// The file or bundle. Audio Units, which have no file, use an empty path.
    pub path: PathBuf,
    /// Newest modification time inside the file or bundle, in seconds.
    pub modified: u64,
    /// The plugins in the file, or why it could not be scanned.
    pub result: Result<Vec<PluginDescriptor>, String>,
}

/// Every scanned plugin file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginCatalog {
    /// Sorted by format, then path.
    pub entries: Vec<CatalogEntry>,
}

impl PluginCatalog {
    /// Every plugin found, in entry order.
    pub fn plugins(&self) -> impl Iterator<Item = &PluginDescriptor> {
        self.entries
            .iter()
            .filter_map(|entry| entry.result.as_ref().ok())
            .flatten()
    }

    /// Files that failed to scan, with the reason.
    pub fn failures(&self) -> impl Iterator<Item = (&CatalogEntry, &str)> {
        self.entries.iter().filter_map(|entry| match &entry.result {
            Err(reason) => Some((entry, reason.as_str())),
            Ok(_) => None,
        })
    }
}
