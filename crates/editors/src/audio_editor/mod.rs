//! The audio editor: one audio file's waveform with zoom, scroll and a
//! selection, destructive edits with undo, recording, save as a new WAV and
//! send to the playlist.

mod actions;
mod component;
mod config;
mod paint;
mod types;

pub use actions::key_bindings;
pub use types::{AudioEditor, AudioEditorEvent};

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
