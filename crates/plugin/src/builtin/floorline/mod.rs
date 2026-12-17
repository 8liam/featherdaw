//! A split-band bass drive: a clean, mono sub under the crossover and an
//! oversampled shaper with stereo width above it.

mod config;
#[allow(clippy::module_inception)]
mod floorline;
mod layout;
pub(super) use layout::layout;

#[cfg(test)]
mod tests;

pub use config::FLOORLINE_ID;
pub(super) use floorline::factory;
