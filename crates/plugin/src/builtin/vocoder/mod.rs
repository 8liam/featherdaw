//! A channel vocoder. The input is the modulator; the carrier is an internal
//! oscillator chord, the sidechain key, or internal voices playing the
//! notes routed to the track.

mod band_tap;
mod carrier;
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
