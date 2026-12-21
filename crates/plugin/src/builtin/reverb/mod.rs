//! A Freeverb-style reverb with size, decay, damping, predelay and width,
//! a pitch-shifted shimmer loop and a large modulated Cloud engine.

mod layout;
pub(super) use layout::layout;
mod cloud;
mod config;
#[allow(clippy::module_inception)]
mod reverb;

#[cfg(test)]
mod tests;

pub use config::REVERB_ID;
pub(super) use reverb::{factory, metered_factory};

/// Parameter ids other built-ins drive.
pub(super) mod ids {
    pub(in crate::builtin) use super::config::{DECAY, MIX, SIZE};
}
