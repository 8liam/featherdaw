//! Preset types.

use serde::{Deserialize, Serialize};

use crate::state::ProcessorConfig;

/// A named processor setup that can be saved to a `.ospreset` file and loaded
/// into any instrument or effect of the same kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// Format version of the file.
    pub version: u32,
    /// Name shown in the preset menu.
    pub name: String,
    /// The processor kind and its saved state.
    pub config: ProcessorConfig,
    /// Words the preset browser filters by, such as `bass` or `dark`.
    /// Older files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// Why a preset could not be read or built.
#[derive(Debug, thiserror::Error)]
pub enum PresetError {
    /// The text is not a preset.
    #[error("not a preset file: {0}")]
    Json(#[from] serde_json::Error),
    /// The file comes from a newer version of the app.
    #[error("preset format {found} is newer than the supported format {supported}")]
    NewerFormat {
        /// Version in the file.
        found: u32,
        /// Version this build reads.
        supported: u32,
    },
    /// A factory preset names a parameter the processor does not have.
    #[error("{processor} has no parameter named {name}")]
    UnknownParam {
        /// Processor id.
        processor: String,
        /// Parameter name.
        name: String,
    },
    /// A factory preset value lies outside the parameter's range.
    #[error("{processor} {name} = {value} is out of range")]
    OutOfRange {
        /// Processor id.
        processor: String,
        /// Parameter name.
        name: String,
        /// The value.
        value: f64,
    },
    /// The processor of a factory preset is not registered.
    #[error("processor {0} is not registered")]
    UnknownProcessor(String),
    /// The processor refuses the saved state of a factory preset, such as an
    /// Atlas layer naming a patch that does not exist.
    #[error("{processor} refuses the preset state: {reason}")]
    InvalidState {
        /// Processor id.
        processor: String,
        /// Why the processor refused it.
        reason: String,
    },
}
