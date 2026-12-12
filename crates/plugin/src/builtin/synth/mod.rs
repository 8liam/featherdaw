//! A small polyphonic subtractive synth: one oscillator, ADSR and a
//! resonant low-pass filter per voice.

mod layout;
pub(super) use layout::layout;
mod config;
mod params;
#[allow(clippy::module_inception)]
mod synth;
mod voice;

#[cfg(test)]
mod tests;

pub use config::SYNTH_ID;
pub(super) use synth::factory;
