//! Visual tap and analyzer constants.

/// Frames the tap keeps per channel. A power of two.
pub const TAP_FRAMES: usize = 8192;
/// FFT length of the spectrum analyzer. A power of two, at most `TAP_FRAMES`.
pub const FFT_SIZE: usize = 4096;
/// Lowest frequency the analyzer shows, in hertz.
pub const SPECTRUM_MIN_HZ: f64 = 20.0;
/// Highest frequency the analyzer shows, in hertz (or Nyquist if lower).
pub const SPECTRUM_MAX_HZ: f64 = 20_000.0;
/// Level reported for silence, in dBFS.
pub const SILENCE_DB: f32 = -160.0;
/// Decibels per factor of ten in amplitude.
pub const DB_PER_DECADE: f32 = 20.0;
