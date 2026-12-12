//! Prism: a wavetable synthesizer with two scanning oscillators, warp modes,
//! unison, sub and noise, two filters, four envelopes, four LFOs, a
//! modulation matrix and an effect chain. Its tables are generated from
//! formulas; the blob may name one of the user's own wavetable files.

mod layout;
pub(super) use layout::layout;
mod config;
mod fx;
mod params;
mod patch;
#[allow(clippy::module_inception)]
mod prism;
mod tables;
mod voice;
mod wav;

#[cfg(test)]
mod tests;

pub use config::PRISM_ID;
pub(super) use prism::factory;
pub use wav::wavetable_name;
