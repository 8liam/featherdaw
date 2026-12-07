//! Owns the output stream and connects it to the engine bridge.

#[allow(clippy::module_inception)]
mod audio;
mod types;

pub(crate) use audio::{init, restart};
