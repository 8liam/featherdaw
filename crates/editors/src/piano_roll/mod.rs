//! The note editor.

pub mod actions;
mod component;
mod config;
pub(crate) mod interaction;
pub(crate) mod keyboard;
pub(crate) mod paint;
pub(crate) mod playhead;
mod types;
pub(crate) mod velocity_lane;

pub use actions::key_bindings;
pub use types::*;
