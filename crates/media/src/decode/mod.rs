//! File decoding.

pub(crate) mod decoder;
mod many;

pub use decoder::{decode_file, decode_file_with_head};
pub use many::decode_files;
