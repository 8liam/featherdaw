//! Descant, a vocal harmonizer: up to four voices that follow a monophonic
//! lead by scale degree, by semitones or by the notes a channel
//! sends to its mixer track.

mod chord;
mod config;
#[allow(clippy::module_inception)]
mod descant;
mod layout;
mod params;
mod voice;

#[cfg(test)]
mod tests;

pub use config::DESCANT_ID;
pub(super) use descant::factory;
pub(super) use layout::layout;
