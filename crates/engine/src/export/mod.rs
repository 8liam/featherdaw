//! Offline rendering to a file.

pub(crate) mod wav;

pub use wav::{export_wav, export_wav_with_progress};
