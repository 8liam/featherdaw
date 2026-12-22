//! Owns the output stream and connects it to the engine bridge.

#[allow(clippy::module_inception)]
mod audio;
mod config;
pub(crate) mod input;
pub(crate) mod midi;
pub(crate) mod monitor;
pub(crate) mod mpe;
mod types;

#[cfg(test)]
pub(crate) use audio::init_with;
pub(crate) use audio::{
    attach, init, initialized, list_devices, monitor_opener, open, open_in_background, open_now,
    running, set_settings, settings, suspend,
};
pub(crate) use types::{Opened, PendingAudio};
