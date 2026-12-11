//! Decoding, encoding, resampling, waveform peaks and the peak cache.

pub mod config;
mod decode;
mod encode;
mod error;
mod peaks;
mod probe;
mod resample;
mod types;

pub use decode::decode_file;
pub use encode::{EncodeFormat, FlacBits, encode_file};
pub use error::MediaError;
pub use peaks::{PeakCache, compute_peaks};
pub use probe::probe_info;
pub use types::*;
