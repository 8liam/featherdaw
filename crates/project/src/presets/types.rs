//! Preset list types.

use std::path::PathBuf;

/// Where a preset file lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetSource {
    /// Shipped with the app.
    Factory,
    /// Saved by the user, in the config directory.
    User,
}

/// A preset file found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetEntry {
    /// Name stored in the file.
    pub name: String,
    /// The file.
    pub path: PathBuf,
    /// Factory or user.
    pub source: PresetSource,
}
