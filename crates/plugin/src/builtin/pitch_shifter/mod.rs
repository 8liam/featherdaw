//! A delay-line pitch shifter: two crossfaded read taps sweep through a short
//! window, so pitch moves without changing length.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod pitch_shifter;

#[cfg(test)]
mod tests;

pub use config::PITCH_SHIFTER_ID;
pub(super) use layout::layout;
pub(super) use pitch_shifter::factory;
