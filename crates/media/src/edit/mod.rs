//! Destructive audio editing: frame range operations on a decoded file,
//! a clipboard, undo and redo, and saving the result as a new WAV file.

mod config;
mod error;
mod file;
mod history;
mod isolate;
mod noise;
mod ops;
mod types;

pub use config::*;
pub use error::AudioEditError;
pub use file::{check_output, edit_file, load_audio, load_audio_at, save_wav, unused_output};
pub use history::EditSession;
pub use noise::NoiseProfile;
pub use ops::apply_op;
pub use types::*;

#[cfg(test)]
mod tests;
