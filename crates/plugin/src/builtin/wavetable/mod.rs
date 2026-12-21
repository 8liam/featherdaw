//! Wavetable: a two-oscillator wavetable synth. Each oscillator scans one of
//! ten generated tables (band-limited per octave, so high notes stay clean)
//! with up to eight detuned, spread unison copies. A sub and coloured noise
//! join them into a driven low, high or band pass filter at 12 or 24 dB.
//! Two envelopes, two tempo-syncable LFOs, velocity, key and a per-note
//! random value feed an eight-slot matrix. Poly, mono and legato modes glide.

mod config;
mod layout;
mod params;
mod patch;
mod tables;
mod voice;
#[allow(clippy::module_inception)]
mod wavetable;

#[cfg(test)]
mod tests;

pub use config::WAVETABLE_ID;
pub(super) use layout::layout;
pub(super) use wavetable::factory;
