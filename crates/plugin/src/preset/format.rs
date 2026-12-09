//! Reading and writing preset text.

use super::config::PRESET_VERSION;
use super::types::{Preset, PresetError};
use crate::state::ProcessorConfig;

impl Preset {
    /// A preset of the current version. Parameters are sorted by id.
    pub fn new(name: impl Into<String>, mut config: ProcessorConfig) -> Self {
        config.state.normalize();
        Self {
            version: PRESET_VERSION,
            name: name.into(),
            config,
        }
    }

    /// The file text: pretty JSON with a trailing newline.
    pub fn to_json(&self) -> Result<String, PresetError> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    /// Parses file text, refusing newer versions and cleaning up parameters.
    pub fn from_json(text: &str) -> Result<Self, PresetError> {
        let mut preset: Self = serde_json::from_str(text)?;
        if preset.version > PRESET_VERSION {
            return Err(PresetError::NewerFormat {
                found: preset.version,
                supported: PRESET_VERSION,
            });
        }
        preset.config.state.normalize();
        Ok(preset)
    }
}
