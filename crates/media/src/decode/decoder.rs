//! symphonia decoding.

use std::path::Path;

use studio_core::SampleBuffer;

use crate::error::MediaError;

/// Decodes a file to planar audio at `target_sample_rate`.
pub fn decode_file(_path: &Path, _target_sample_rate: u32) -> Result<SampleBuffer, MediaError> {
    // STUB(A): probe, decode, downmix and resample.
    Err(MediaError::NotImplemented)
}
