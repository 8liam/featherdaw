//! A Freeverb-style reverb with size, decay, damping, predelay and width.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod reverb;

#[cfg(test)]
mod tests;

pub use config::REVERB_ID;
pub(super) use reverb::factory;

/// Parameter ids other built-ins drive.
pub(super) mod ids {
    pub(in crate::builtin) use super::config::{DECAY, MIX, SIZE};
}
