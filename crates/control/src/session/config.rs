//! Session defaults.

/// Spectrum bands of a visualizer readout when the request gives none.
pub(super) const DEFAULT_READOUT_BANDS: usize = 16;
/// Most spectrum bands a visualizer readout returns.
pub(super) const MAX_READOUT_BANDS: usize = 128;

/// Sample rate of a render when the request gives none.
pub(super) const DEFAULT_RENDER_SAMPLE_RATE: u32 = studio_core::DEFAULT_SAMPLE_RATE;
