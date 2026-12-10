//! Cache types.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::types::Analysis;

/// Analysis results keyed by canonical path, size and modification time.
#[derive(Debug, Clone)]
pub struct AnalysisCache {
    pub(super) dir: PathBuf,
}

/// What a cache file holds. The key fields are checked on every read.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    pub version: u32,
    pub path: PathBuf,
    pub size: u64,
    pub modified_nanos: u128,
    pub analysis: Analysis,
}

/// Identity of a file on disk at one moment.
pub(super) struct FileKey {
    pub path: PathBuf,
    pub size: u64,
    pub modified_nanos: u128,
}
