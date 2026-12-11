//! A 3 to 5 band compressor and maximizer with a brickwall output limiter.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod multiband;

#[cfg(test)]
mod tests;

pub use config::MULTIBAND_ID;
pub(super) use multiband::factory;
