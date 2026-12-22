//! Reading and writing preset text.

use super::config::{MAX_TAG_CHARS, MAX_TAGS, PRESET_VERSION};
use super::types::{Preset, PresetError};
use crate::state::ProcessorConfig;

impl Preset {
    /// A preset of the current version. Parameters are sorted by id. The
    /// sandbox setting belongs to the project, so it is left out.
    pub fn new(name: impl Into<String>, mut config: ProcessorConfig) -> Self {
        config.state.normalize();
        config.sandbox = None;
        if let Some(chain) = &mut config.state.chain {
            for (_, node) in chain.processors_mut() {
                node.sandbox = None;
            }
        }
        Self {
            version: PRESET_VERSION,
            name: name.into(),
            config,
            tags: Vec::new(),
        }
    }

    /// The same preset with `tags`, cleaned by [`clean_tags`].
    #[must_use]
    pub fn with_tags<S: AsRef<str>>(mut self, tags: impl IntoIterator<Item = S>) -> Self {
        self.tags = clean_tags(tags);
        self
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
        preset.tags = clean_tags(&preset.tags);
        Ok(preset)
    }
}

/// Tags as the browser shows them: trimmed, lower case, without empty or
/// repeated ones, each at most `MAX_TAG_CHARS` characters and at most
/// `MAX_TAGS` of them, in the order given.
pub fn clean_tags<S: AsRef<str>>(tags: impl IntoIterator<Item = S>) -> Vec<String> {
    let mut cleaned: Vec<String> = Vec::new();
    for tag in tags {
        let tag: String = tag
            .as_ref()
            .trim()
            .to_lowercase()
            .chars()
            .take(MAX_TAG_CHARS)
            .collect();
        if !tag.is_empty() && !cleaned.contains(&tag) && cleaned.len() < MAX_TAGS {
            cleaned.push(tag);
        }
    }
    cleaned
}
