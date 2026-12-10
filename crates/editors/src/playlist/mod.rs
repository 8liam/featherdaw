//! The song arrangement editor.

pub mod actions;
mod component;
mod config;
pub(crate) mod interaction;
pub(crate) mod paint;
pub(crate) mod pattern_picker;
pub(crate) mod playhead;
pub(crate) mod preview;
mod types;

pub use actions::key_bindings;
pub use types::*;
