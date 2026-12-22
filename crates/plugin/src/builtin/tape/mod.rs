//! Tape: saturation with bias, wow and flutter, hiss, head bump and high
//! roll-off. Made for warming buses and melodies.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod tape;

#[cfg(test)]
mod tests;

pub use config::TAPE_ID;
pub(super) use layout::layout;
pub(super) use tape::factory;
