//! Display constants for parameter values.

/// Unit suffixes.
pub(super) const DB_SUFFIX: &str = " dB";
pub(super) const HZ_SUFFIX: &str = " Hz";
pub(super) const KHZ_SUFFIX: &str = " kHz";
pub(super) const MS_SUFFIX: &str = " ms";
pub(super) const SECONDS_SUFFIX: &str = " s";
pub(super) const PERCENT_SUFFIX: &str = "%";
pub(super) const SEMITONES_SUFFIX: &str = " st";
/// Text of a toggle.
pub(super) const ON: &str = "On";
pub(super) const OFF: &str = "Off";
/// Text of silence on a decibel parameter.
pub(super) const MINUS_INFINITY: &str = "-inf dB";
/// Decibel values at or below this read as silence.
pub(super) const DB_FLOOR: f64 = -96.0;
/// Hertz values at or above this are shown in kHz.
pub(super) const KHZ_FROM: f64 = 1_000.0;
/// Millisecond values at or above this are shown in seconds.
pub(super) const SECONDS_FROM: f64 = 1_000.0;
/// Hertz and millisecond values below this are shown with decimals.
pub(super) const FINE_BELOW: f64 = 10.0;
/// Milliseconds or hertz in one second or kilohertz.
pub(super) const THOUSAND: f64 = 1_000.0;
/// Percent parameters store 0.0 to 1.0.
pub(super) const PERCENT_SCALE: f64 = 100.0;
/// A toggle reads as on above this.
pub(super) const TOGGLE_THRESHOLD: f64 = 0.5;
