//! FLAC, MP3 and Ogg Vorbis encoding of interleaved float audio.

#[allow(clippy::module_inception)]
mod encode;
#[cfg(test)]
mod tests;
mod types;

pub use encode::encode_file;
pub use types::{EncodeFormat, FlacBits};
