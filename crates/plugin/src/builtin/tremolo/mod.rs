//! Tremolo: volume or pan moved by a tempo-synced or free LFO, with sine,
//! triangle, smoothed square and sample-and-hold shapes.

mod config;
mod layout;
mod shape;
#[allow(clippy::module_inception)]
mod tremolo;

#[cfg(test)]
mod tests;

pub use config::TREMOLO_ID;
pub(super) use layout::layout;
pub(super) use tremolo::factory;
