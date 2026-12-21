//! Formant Shifter: moves the spectral envelope of a voice (its formants)
//! without moving its pitch, with an optional pitch shift that keeps the
//! formants where they are.

mod config;
#[allow(clippy::module_inception)]
mod formant;
mod layout;

#[cfg(test)]
mod tests;

pub use config::FORMANT_ID;
pub(super) use formant::factory;
pub(super) use layout::layout;
