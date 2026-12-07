//! Waveform peaks.

pub(crate) mod cache;
pub(crate) mod compute;

pub use cache::PeakCache;
pub use compute::compute_peaks;
