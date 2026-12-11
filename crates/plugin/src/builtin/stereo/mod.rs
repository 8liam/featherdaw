//! A stereo tool: width per band, mid/side gain, Haas delay, balance and
//! a pan LFO, polarity and mono bass.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod stereo;

#[cfg(test)]
mod tests;

pub use config::STEREO_ID;
pub(super) use stereo::factory;
