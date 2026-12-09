//! A Freeverb-style reverb with size, decay, damping, predelay and width.

mod config;
#[allow(clippy::module_inception)]
mod reverb;

#[cfg(test)]
mod tests;

pub use config::REVERB_ID;
pub(super) use reverb::factory;
