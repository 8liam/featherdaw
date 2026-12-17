//! Grain Haze: granular processing of live input. The input fills a circular
//! buffer that windowed grains read back at shifted, optionally scale-locked
//! pitches, with freeze and feedback.

mod config;
#[allow(clippy::module_inception)]
mod grainhaze;
mod layout;
pub(super) use layout::layout;

#[cfg(test)]
mod tests;

pub use config::GRAINHAZE_ID;
pub(super) use grainhaze::factory;
