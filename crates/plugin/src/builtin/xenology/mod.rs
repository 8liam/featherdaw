//! Xenology: a workstation-style synthesizer. Each note plays a tone of up
//! to four partials, and each partial is a whole synth voice: a virtual-analog,
//! generated multisample-style or noise oscillator, a pitch envelope, a
//! multi-mode filter with its own envelope, an amp envelope and two LFOs, with
//! key and velocity ranges. Partials 1-2 and 3-4 pair up through ring
//! modulation, cross FM or hard sync. A tone adds poly, mono and legato
//! modes, portamento, unison, analog drift, four macros routed by an
//! eight-slot matrix, one multi-effect and chorus and reverb sends.

mod config;
mod fx;
mod layout;
mod osc;
mod params;
mod voice;
mod waves;
#[allow(clippy::module_inception)]
mod xenology;

#[cfg(test)]
mod tests;

pub use config::XENOLOGY_ID;
pub(super) use layout::layout;
pub(super) use xenology::factory;
