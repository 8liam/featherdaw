//! Preset list types.

use std::path::PathBuf;

use studio_plugin::ProcessorId;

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
    /// Browser tags: the file's own, or a factory preset's role and genres.
    pub tags: Vec<String>,
    /// Whether the user starred it.
    pub favourite: bool,
    /// The processor it is for.
    pub processor: ProcessorId,
}
