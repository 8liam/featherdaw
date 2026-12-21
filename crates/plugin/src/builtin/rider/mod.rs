//! Vocal Rider: rides the gain of a vocal towards a target level, like a
//! hand on the fader, before any compressor.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod rider;

#[cfg(test)]
mod tests;

pub use config::RIDER_ID;
pub(super) use layout::layout;
pub(super) use rider::factory;
