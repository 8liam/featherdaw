//! Ducker: volume shaping in time with the song, or triggered by hits on
//! the sidechain. Draws the classic sidechain pump without a kick on the
//! track.

mod config;
mod curve;
#[allow(clippy::module_inception)]
mod ducker;
mod layout;

#[cfg(test)]
mod tests;

pub use config::DUCKER_ID;
pub(super) use ducker::factory;
pub(super) use layout::layout;
