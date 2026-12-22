//! Owns the output stream and connects it to the engine bridge.

#[allow(clippy::module_inception)]
mod audio;
mod config;
pub(crate) mod input;
pub(crate) mod midi;
pub(crate) mod monitor;
pub(crate) mod mpe;
mod types;

pub(crate) use audio::{init, initialized, open, restart, set_settings, settings};
pub(crate) use types::PendingAudio;
