//! Project layer errors.

use std::{io, path::PathBuf};

use studio_core::EditError;
use studio_utils::paths::PathsError;

/// Why a project operation failed.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// An edit could not be applied.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// The config directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// The project or settings could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// File involved in the operation.
        path: PathBuf,
        /// Underlying IO failure.
        source: io::Error,
    },
    /// JSON could not be parsed or written.
    #[error("{path}: {source}")]
    Json {
        /// File involved in the operation.
        path: PathBuf,
        /// Underlying JSON failure.
        source: serde_json::Error,
    },
    /// A preset file could not be read.
    #[error("{path}: {source}")]
    Preset {
        /// File involved in the operation.
        path: PathBuf,
        /// Why the preset is unusable.
        source: studio_plugin::PresetError,
    },
    /// The file requires a newer reader.
    #[error("project format {found} is newer than the supported format {supported}")]
    NewerFormat {
        /// Version in the file.
        found: u32,
        /// Version supported by this app.
        supported: u32,
    },
    /// No migration exists for this older version.
    #[error("no migration from project format {0}")]
    UnsupportedFormat(u32),
    /// A newer operation or edit superseded this file operation.
    #[error("project file operation was superseded")]
    OperationSuperseded,
    /// A MIDI file could not be read.
    #[error("{path}: {source}")]
    Midi {
        /// File involved in the operation.
        path: PathBuf,
        /// Why it is unusable.
        source: crate::midi::MidiError,
    },
    /// An FL Studio project could not be read.
    #[error("{path}: {source}")]
    Flp {
        /// File involved in the operation.
        path: PathBuf,
        /// Why it is unusable.
        source: crate::io::flp::FlpError,
    },
    /// A zip package could not be read or written.
    #[error("{path}: {source}")]
    Zip {
        /// Package file.
        path: PathBuf,
        /// Underlying zip failure.
        source: zip::result::ZipError,
    },
    /// A zip package is unsafe or incomplete, or its folder is unusable.
    #[error("{path}: {reason}")]
    Package {
        /// Package file or target folder.
        path: PathBuf,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// A template name cannot be a file name.
    #[error("invalid template name: {0}")]
    TemplateName(&'static str),
    /// A preset name is empty or too long.
    #[error("invalid preset name: {0}")]
    PresetName(&'static str),
    /// The user preset folder is not available.
    #[error("the user preset folder is not available")]
    NoPresetFolder,
    /// The file is not a preset in the user preset folder, so it cannot be
    /// renamed, deleted or overwritten.
    #[error("{0} is not a user preset")]
    NotUserPreset(PathBuf),
    /// Another user preset already has this name.
    #[error("a preset named {name:?} already exists at {path}")]
    PresetExists {
        /// The wanted name.
        name: String,
        /// The file that has it.
        path: PathBuf,
    },
    /// No template has this name.
    #[error("no template named {0:?}")]
    TemplateNotFound(String),
    /// The project contains a value outside the model's supported range.
    #[error("invalid project: {0}")]
    InvalidProject(&'static str),
}
