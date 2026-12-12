//! The saved part of Atlas that is not a parameter: which patch each layer
//! plays. Stored as JSON in the processor blob; an empty blob is a new Atlas
//! with the default built-in patch on layer 1.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::config::{ATLAS_ID, ATLAS_LAYERS, DEFAULT_PATCH};
use crate::{PluginError, ProcessorId, StateBlob};

/// Where one layer's patch comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AtlasPatch {
    /// A built-in patch, by name from `ATLAS_BUILTIN_PATCHES`.
    Builtin {
        /// Patch name.
        name: String,
    },
    /// An SFZ or SF2 file in the user's library.
    File {
        /// Absolute path.
        path: PathBuf,
        /// SF2 preset index in file order, from 0. Ignored for SFZ.
        #[serde(default)]
        preset: u16,
    },
}

impl AtlasPatch {
    /// Whether this is an SF2 file, which has presets to step through.
    pub fn is_sf2(&self) -> bool {
        matches!(self, Self::File { path, .. } if is_sf2(path))
    }

    /// A short name for display: the built-in name or the file name.
    pub fn label(&self) -> String {
        match self {
            Self::Builtin { name } => name.clone(),
            Self::File { path, preset } => {
                let file = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                if is_sf2(path) {
                    format!("{file} #{preset}")
                } else {
                    file
                }
            }
        }
    }
}

pub(super) fn is_sf2(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(super::config::SF2_EXTENSION))
}

/// The patch of every layer; `None` is an empty layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasState {
    /// One entry per layer.
    pub layers: [Option<AtlasPatch>; ATLAS_LAYERS],
}

impl Default for AtlasState {
    fn default() -> Self {
        let mut layers: [Option<AtlasPatch>; ATLAS_LAYERS] = Default::default();
        layers[0] = Some(AtlasPatch::Builtin {
            name: DEFAULT_PATCH.to_owned(),
        });
        Self { layers }
    }
}

impl AtlasState {
    /// Reads a saved blob.
    pub fn from_blob(blob: &StateBlob) -> Result<Self, PluginError> {
        if blob.0.is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&blob.0).map_err(|error| PluginError::InvalidState {
            id: ProcessorId::new(ATLAS_ID),
            reason: format!("expected Atlas layer JSON: {error}"),
        })
    }

    /// The blob that saves this state.
    pub fn to_blob(&self) -> StateBlob {
        // Only a path that is not UTF-8 fails; that state saves as the default.
        StateBlob(serde_json::to_vec(self).unwrap_or_default())
    }
}
