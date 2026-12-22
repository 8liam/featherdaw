//! Wavetable: a two-oscillator wavetable synth. Each oscillator scans one of
//! ten generated tables or an imported file (band-limited per octave, so
//! high notes stay clean) with up to eight detuned, spread unison copies and
//! a phase warp: bend, sync, mirror or FM from the other oscillator. A sub
//! and coloured noise join them into two driven low, high or band pass
//! filters at 12 or 24 dB, in series or parallel. Three envelopes, two
//! tempo-syncable LFOs, velocity, key and a per-note random value feed an
//! eight-slot matrix. Poly, mono and legato modes glide.

mod config;
mod decimator;
mod filter;
mod layout;
mod params;
mod patch;
mod preview;
mod tables;
mod voice;
mod warp;
#[allow(clippy::module_inception)]
mod wavetable;

#[cfg(test)]
mod tests;

pub use config::WAVETABLE_ID;
pub(super) use layout::layout;
pub(in crate::builtin) use params::FILE_PARAMS;
pub(super) use wavetable::factory;
