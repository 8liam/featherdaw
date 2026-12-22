//! A 3 to 5 band compressor and maximizer: downward and upward compression
//! per band, a sidechain input and a brickwall output limiter.

mod layout;
pub(super) use layout::layout;
mod config;
mod controller;
#[allow(clippy::module_inception)]
mod multiband;

#[cfg(test)]
mod tests;

pub use config::MULTIBAND_ID;
pub(super) use controller::factory;
