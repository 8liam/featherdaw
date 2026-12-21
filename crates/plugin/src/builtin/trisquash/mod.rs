//! A 3-band compressor that pushes loud parts down and lifts quiet parts up,
//! with one Depth and one Time macro. Made for squashed leads, 808s and
//! full beats.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod trisquash;

#[cfg(test)]
mod tests;

pub use config::TRISQUASH_ID;
pub(super) use trisquash::factory;
