//! Shimmer: a large hall whose tail is pitch-shifted and fed back in, so
//! it climbs (or falls) in octaves and fifths as it rings, with a freeze
//! that holds the hall.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod shimmer;

#[cfg(test)]
mod tests;

pub use config::SHIMMER_ID;
pub(super) use layout::layout;
pub(super) use shimmer::factory;
