//! The song arrangement editor.

pub mod actions;
pub(crate) mod cache;
pub(crate) mod clip_properties;
mod component;
pub(crate) mod config;
pub(crate) mod fades;
pub(crate) mod gain;
pub(crate) mod interaction;
pub(crate) mod paint;
pub(crate) mod pattern_picker;
pub(crate) mod playhead;
pub(crate) mod preview;
pub(crate) mod ruler;
mod types;

pub use actions::key_bindings;
pub use types::*;
