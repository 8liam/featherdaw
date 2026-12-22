//! Plume, the pitch editor: the notes sung in one audio file as feathers on
//! a key grid. Notes move, stretch, split and join; the result is heard,
//! rendered to a new WAV or written to a pattern. The source file is never
//! changed.

mod actions;
mod component;
mod config;
mod gesture;
mod output;
mod paint;
mod toolbar;
mod types;
mod voice;

pub use actions::key_bindings;
pub use types::PitchEditor;

#[cfg(test)]
mod tests;
