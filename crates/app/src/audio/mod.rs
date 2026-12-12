//! Owns the output stream and connects it to the engine bridge.

#[allow(clippy::module_inception)]
mod audio;
pub(crate) mod input;
pub(crate) mod midi;
pub(crate) mod monitor;
mod types;

pub(crate) use audio::{init, initialized, restart, set_settings, settings};
