//! Visualizer constants.

/// Registry id of the Visualizer.
pub const VISUALIZER_ID: &str = "openstudio.visualizer";
/// Registry id of the Spectrum Analyzer.
pub const SPECTRUM_ID: &str = "openstudio.spectrum";
/// Menu names.
pub(super) const VISUALIZER_NAME: &str = "Visualizer";
pub(super) const SPECTRUM_NAME: &str = "Spectrum Analyzer";

/// Parameter ids. Saved in projects: never renumber.
pub const SCOPE_TIME: u32 = 0;
pub const RELEASE: u32 = 1;
pub const RANGE: u32 = 2;
pub const TILT: u32 = 3;
pub const SPEED: u32 = 4;

/// Parameter names.
pub(super) const SCOPE_TIME_NAME: &str = "Scope time";
pub(super) const RELEASE_NAME: &str = "Meter release";
pub(super) const RANGE_NAME: &str = "Range";
pub(super) const TILT_NAME: &str = "Tilt";
pub(super) const SPEED_NAME: &str = "Speed";

/// Ranges and defaults.
pub(super) const SCOPE_TIME_RANGE: (f64, f64) = (5.0, 160.0);
pub const SCOPE_TIME_DEFAULT: f64 = 40.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (50.0, 3000.0);
pub(super) const RELEASE_DEFAULT: f64 = 300.0;
/// Decibels shown below 0 dBFS.
pub(super) const RANGE_RANGE: (f64, f64) = (24.0, 120.0);
pub const RANGE_DEFAULT: f64 = 72.0;
/// Slope added to the spectrum, in dB per octave above 1 kHz, so mixes
/// read flat.
pub(super) const TILT_RANGE: (f64, f64) = (0.0, 6.0);
pub const TILT_DEFAULT: f64 = 3.0;
/// Spectrogram columns per screen refresh, as a fraction.
pub(super) const SPEED_RANGE: (f64, f64) = (0.1, 1.0);
pub const SPEED_DEFAULT: f64 = 0.5;

/// RMS averaging time, in seconds.
pub(super) const RMS_SECONDS: f64 = 0.3;
