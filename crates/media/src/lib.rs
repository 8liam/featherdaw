//! Decoding, encoding, resampling, time stretching, loudness, note-by-note
//! pitch editing, waveform peaks and the peak cache.

pub mod config;
mod decode;
pub mod edit;
mod encode;
mod error;
mod loudness;
mod peaks;
pub mod pitch;
mod probe;
mod resample;
mod stretch;
mod types;

pub use decode::{decode_file, decode_file_with_head, decode_files};
pub use encode::{EncodeFormat, FlacBits, encode_file};
pub use error::MediaError;
pub use loudness::integrated_loudness_channels;
pub use peaks::{PeakCache, compute_peaks, compute_plane_peaks};
pub use probe::probe_info;
pub use stretch::time_stretch;
pub use types::*;
