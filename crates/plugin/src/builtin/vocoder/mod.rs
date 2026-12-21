//! A channel vocoder. The input is the modulator; the carrier is an internal
//! oscillator chord or the sidechain key.

mod band_tap;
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
