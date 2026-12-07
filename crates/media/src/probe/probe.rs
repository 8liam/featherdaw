//! Header-only inspection.

use std::path::Path;

use crate::error::MediaError;
use crate::types::AudioFileInfo;

/// Reads duration, channels and rate without a full decode.
pub fn probe_info(_path: &Path) -> Result<AudioFileInfo, MediaError> {
    // STUB(A): probe with symphonia.
    Err(MediaError::NotImplemented)
}
