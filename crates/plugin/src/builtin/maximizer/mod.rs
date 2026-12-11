//! A one-knob loudness maximizer: a styled three band compressor and a
//! brickwall limiter driven by a single amount.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod maximizer;

#[cfg(test)]
mod tests;

pub use config::MAXIMIZER_ID;
pub(super) use maximizer::factory;
