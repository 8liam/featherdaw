//! DSP constants.

/// Pi as `f64`.
pub(in crate::builtin) const PI: f64 = std::f64::consts::PI;
/// Butterworth Q for a 2-pole filter.
pub(in crate::builtin) const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Highest filter frequency as a share of the sample rate.
pub(in crate::builtin) const MAX_FREQ_RATIO: f64 = 0.49;
/// Lowest filter frequency in Hz.
pub(super) const MIN_FREQ: f64 = 5.0;
/// Magnitudes below this are flushed to zero in feedback paths.
pub(super) const DENORMAL_FLOOR: f32 = 1.0e-20;
/// Level below which a linear value reads as silence.
pub(super) const SILENCE: f32 = 1.0e-9;
/// Decibels per decade of amplitude.
pub(super) const DB_PER_DECADE: f32 = 20.0;
/// Milliseconds in a second.
pub(in crate::builtin) const MS_PER_SECOND: f64 = 1_000.0;
/// Cutoff of the DC blocker in Hz.
pub(super) const DC_CUTOFF: f64 = 10.0;
/// Ramp time of smoothed gain, mix and cutoff parameters.
pub(in crate::builtin) const PARAM_SMOOTHING_SECONDS: f64 = 0.010;
/// Frames between coefficient updates while a filter parameter ramps.
pub(in crate::builtin) const SMOOTHING_BLOCK: usize = 16;
/// Samples the spectrum tap keeps (a power of two).
pub(super) const SPECTRUM_HISTORY: usize = 4_096;
/// FFT length of the spectrum display.
pub(super) const SPECTRUM_FFT: usize = 2_048;
/// Points of the spectrum display, log spaced.
pub(super) const SPECTRUM_POINTS: usize = 96;
/// Frequency range of the spectrum display.
pub(in crate::builtin) const SPECTRUM_MIN_HZ: f64 = 20.0;
pub(in crate::builtin) const SPECTRUM_MAX_HZ: f64 = 20_000.0;
/// Level at the bottom of the spectrum display; the top is 0 dBFS.
pub(super) const SPECTRUM_FLOOR_DB: f32 = -90.0;
