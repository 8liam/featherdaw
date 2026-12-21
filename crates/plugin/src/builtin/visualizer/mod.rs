//! Display-only effects that pass audio through unchanged: the Visualizer
//! (oscilloscope, spectrum, peak and RMS meters) and the Spectrum Analyzer
//! (spectrum curve and scrolling spectrogram).

mod config;
mod layout;
pub(super) use layout::{spectrum_layout, visualizer_layout};
#[allow(clippy::module_inception)]
mod visualizer;

#[cfg(test)]
mod tests;

pub use config::{
    RANGE, RANGE_DEFAULT, RELEASE, SCOPE_TIME, SCOPE_TIME_DEFAULT, SPECTRUM_ID, SPEED,
    SPEED_DEFAULT, TILT, TILT_DEFAULT, VISUALIZER_ID,
};
pub(super) use visualizer::{spectrum_factory, visualizer_factory};
