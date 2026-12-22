//! Prism: a wavetable synthesizer with three scanning oscillators, warp
//! modes, unison, sub and noise, two filters with per-source routing, four
//! envelopes, eight LFOs, eight macros, a 16-row modulation matrix and an
//! effect rack. Its tables are generated from formulas; the blob may name
//! the user's own wavetable file for oscillators A and B.

mod layout;
pub(super) use layout::layout;
pub(in crate::builtin) use params::FILE_PARAMS;
mod config;
mod envelope;
mod filter;
mod fx;
mod hyper;
mod params;
mod patch;
pub mod preview;
#[allow(clippy::module_inception)]
mod prism;
mod tables;
mod voice;

#[cfg(test)]
mod flagship_tests;
#[cfg(test)]
mod tests;

pub use config::PRISM_ID;
pub(super) use prism::factory;
