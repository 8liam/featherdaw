//! A loudness map of stereo audio, third-octave bands over time, and what
//! it says about how parts sit together: who fills which band and how much
//! of a part is heard over the rest.

pub mod config;
mod dips;
#[allow(clippy::module_inception)]
mod scan;
#[cfg(test)]
mod tests;

pub use config::SCAN_BANDS;
pub use dips::{GainDips, gain_dips};
pub use scan::{Bands, MixScan, Presence, band_centre_hz, ear_weight, presence, scan};
