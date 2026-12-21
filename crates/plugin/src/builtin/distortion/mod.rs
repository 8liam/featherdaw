//! A distortion with three shapers, bit crushing, sample-rate reduction and 2x oversampling.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod distortion;

#[cfg(test)]
mod tests;

pub use config::DISTORTION_ID;
pub(super) use distortion::{factory, metered_factory};
