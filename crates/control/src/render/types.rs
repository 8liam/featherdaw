//! Render settings.

use std::path::PathBuf;

use crate::model::BitDepthSpec;

/// Where and how to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSettings {
    /// WAV file to write.
    pub path: PathBuf,
    /// Frames per second of the file.
    pub sample_rate: u32,
    /// Sample format.
    pub bit_depth: BitDepthSpec,
}
