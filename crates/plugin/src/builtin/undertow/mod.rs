//! Lo-fi tape character: wow and flutter, saturation and head bump, bit and
//! rate crush, hiss and crackle, a tone low-pass and a short smear. Two
//! macros drive it: Age wears the tape, Submerge pulls the sound under water.

mod config;
mod layout;
#[cfg(test)]
mod tests;
#[allow(clippy::module_inception)]
mod undertow;

pub use config::UNDERTOW_ID;
pub(super) use layout::layout;
pub(super) use undertow::factory;
