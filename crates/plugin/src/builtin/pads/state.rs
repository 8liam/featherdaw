//! The Drum Pads' saved state: the sample files of every pad and layer.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::super::sample_kit::reference;
use super::config::{BLOB_VERSION, DEFAULT_KIT, MAX_PAD_LAYERS, PAD_COUNT};
use crate::StateBlob;

/// The samples of one pad, softest velocity layer first. Velocity splits
/// evenly between the layers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadSamples {
    /// `pack:/` references or absolute paths.
    #[serde(default)]
    pub layers: Vec<String>,
}

/// Every pad's samples, saved as the processor's JSON blob. A kit preset
/// saves this with the pad parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PadKit {
    /// Format version of the blob.
    #[serde(default = "version")]
    pub version: u32,
    /// Exactly `PAD_COUNT` pads.
    pub pads: Vec<PadSamples>,
}

fn version() -> u32 {
    BLOB_VERSION
}

/// Why a pad sample could not be set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PadError {
    /// Pad index past the last pad.
    #[error("pad {0} is outside 0..{PAD_COUNT}")]
    Pad(usize),
    /// Layer index past the next free layer or the layer limit.
    #[error("layer {0} is past the pad's next free layer (at most {MAX_PAD_LAYERS} layers)")]
    Layer(usize),
}

impl Default for PadKit {
    /// The bundled kit: one pack sample per pad.
    fn default() -> Self {
        Self {
            version: BLOB_VERSION,
            pads: DEFAULT_KIT
                .iter()
                .map(|reference| PadSamples {
                    layers: vec![(*reference).to_owned()],
                })
                .collect(),
        }
    }
}

impl PadKit {
    /// The kit saved in `blob`: the default kit for an empty blob, `None`
    /// for an unreadable one. Pads and layers past the limits are dropped,
    /// missing pads are empty.
    pub fn from_blob(blob: &StateBlob) -> Option<Self> {
        if blob.0.is_empty() {
            return Some(Self::default());
        }
        let mut kit: Self = serde_json::from_slice(&blob.0).ok()?;
        kit.pads.resize_with(PAD_COUNT, PadSamples::default);
        for pad in &mut kit.pads {
            pad.layers.retain(|layer| !layer.is_empty());
            pad.layers.truncate(MAX_PAD_LAYERS);
        }
        Some(kit)
    }

    /// The JSON blob for this kit.
    pub fn blob(&self) -> StateBlob {
        // Serializing plain strings cannot fail.
        StateBlob(serde_json::to_vec(self).unwrap_or_default())
    }

    /// Points a pad at `path`. `None` replaces every layer with this one
    /// sample; `Some(layer)` replaces that layer or, at the next free index,
    /// adds a louder one.
    pub fn set_sample(
        &mut self,
        pad: usize,
        layer: Option<usize>,
        path: &Path,
    ) -> Result<(), PadError> {
        let samples = self.pads.get_mut(pad).ok_or(PadError::Pad(pad))?;
        let reference = reference(path);
        match layer {
            None => samples.layers = vec![reference],
            Some(index) if index < samples.layers.len() => samples.layers[index] = reference,
            Some(index) if index == samples.layers.len() && index < MAX_PAD_LAYERS => {
                samples.layers.push(reference);
            }
            Some(index) => return Err(PadError::Layer(index)),
        }
        Ok(())
    }

    /// The file name of a pad's first layer, for display.
    pub fn pad_name(&self, pad: usize) -> Option<String> {
        let first = self.pads.get(pad)?.layers.first()?;
        Path::new(first)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }
}
