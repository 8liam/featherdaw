//! File decoding.

pub(crate) mod decoder;
mod many;

pub use decoder::decode_file;
pub use many::decode_files;
