//! ITU-R BS.1770-4 K-weighting and gating, coefficients as in libebur128.

/// Guards logarithms against zero power.
pub(super) const EPSILON: f64 = 1e-12;
/// Stage 1 high shelf centre frequency in Hz.
pub(super) const K_SHELF_HZ: f64 = 1_681.974_450_955_533;
/// Stage 1 high shelf gain in dB.
pub(super) const K_SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
/// Stage 1 high shelf Q.
pub(super) const K_SHELF_Q: f64 = 0.707_175_236_955_419_6;
/// Exponent that derives the shelf's band gain from its high gain.
pub(super) const K_SHELF_BAND_EXPONENT: f64 = 0.499_666_774_154_541_6;
/// Stage 2 high-pass corner in Hz.
pub(super) const K_HIGHPASS_HZ: f64 = 38.135_470_876_024_44;
/// Stage 2 high-pass Q.
pub(super) const K_HIGHPASS_Q: f64 = 0.500_327_037_323_877_3;
/// Offset in the BS.1770 loudness formula.
pub(super) const LUFS_OFFSET: f64 = -0.691;
/// Gating block length in seconds.
pub(super) const LUFS_BLOCK_SECS: f64 = 0.4;
/// Gating block step in seconds (75 % overlap).
pub(super) const LUFS_STEP_SECS: f64 = 0.1;
/// Absolute gate in LUFS.
pub(super) const LUFS_ABSOLUTE_GATE: f64 = -70.0;
/// Relative gate below the absolutely gated loudness, in LU.
pub(super) const LUFS_RELATIVE_GATE: f64 = -10.0;
