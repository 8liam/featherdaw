//! A channel vocoder. The input is the modulator; the carrier is an internal
//! oscillator chord, since effects have no sidechain input.

mod config;
mod layout;
pub(super) use layout::layout;
mod filter;
#[allow(clippy::module_inception)]
mod vocoder;

#[cfg(test)]
mod tests;

pub use config::VOCODER_ID;
pub(super) use vocoder::factory;
