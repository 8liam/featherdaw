//! rubato resampling.

use rubato::audioadapter::Adapter;
use rubato::audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{Fft, FixedSync, Resampler};

use crate::config::RESAMPLE_CHUNK_FRAMES;
use crate::error::MediaError;

/// Converts planar audio between rates. All planes have the same length.
pub(crate) fn resample(
    planes: &[Vec<f32>],
    rate_in: u32,
    rate_out: u32,
) -> Result<Vec<Vec<f32>>, MediaError> {
    let frames = planes.first().map_or(0, Vec::len);
    let input = SequentialSliceOfVecs::new(planes, planes.len(), frames).map_err(to_error)?;
    let mut resampler = Fft::<f32>::new(
        rate_in as usize,
        rate_out as usize,
        RESAMPLE_CHUNK_FRAMES,
        planes.len(),
        FixedSync::Input,
    )
    .map_err(to_error)?;
    let output = resampler
        .process_all(&input, frames, None)
        .map_err(to_error)?;
    Ok((0..planes.len())
        .map(|channel| {
            (0..output.frames())
                .map(|frame| output.read_sample(channel, frame).unwrap_or(0.0))
                .collect()
        })
        .collect())
}

fn to_error(error: impl std::fmt::Display) -> MediaError {
    MediaError::Resample(error.to_string())
}
