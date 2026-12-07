//! WAV export.

use std::path::Path;

use studio_core::RenderSong;

use crate::error::EngineError;
use crate::types::{ExportOptions, ExportReport};

/// Renders `song` offline and writes it to `path`.
pub fn export_wav(
    _song: &RenderSong,
    _sample_rate: u32,
    _options: &ExportOptions,
    _path: &Path,
) -> Result<ExportReport, EngineError> {
    // STUB(A): drive a fresh Renderer and write with hound.
    Err(EngineError::NotImplemented)
}
