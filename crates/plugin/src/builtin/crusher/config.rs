//! Crusher constants.

/// Registry id.
pub const CRUSHER_ID: &str = "openstudio.crusher";
/// Menu name.
pub(super) const NAME: &str = "Crusher";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const BITS: u32 = 0;
pub(super) const RATE: u32 = 1;
pub(super) const DITHER: u32 = 2;
pub(super) const JITTER: u32 = 3;
pub(super) const SMOOTH: u32 = 4;
pub(super) const OUTPUT: u32 = 5;
pub(super) const MIX: u32 = 6;

/// Parameter names.
pub(super) const BITS_NAME: &str = "Bits";
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const DITHER_NAME: &str = "Dither";
pub(super) const JITTER_NAME: &str = "Jitter";
pub(super) const SMOOTH_NAME: &str = "Smooth";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults. Bits are fractional: 4.5 bits is 2^3.5 levels a side.
pub(super) const BITS_RANGE: (f64, f64) = (1.0, 24.0);
pub(super) const BITS_DEFAULT: f64 = 8.0;
pub(super) const RATE_RANGE: (f64, f64) = (100.0, 96_000.0);
pub(super) const RATE_DEFAULT: f64 = 11_025.0;
pub(super) const DITHER_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DITHER_DEFAULT: f64 = 0.0;
pub(super) const JITTER_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const JITTER_DEFAULT: f64 = 0.0;
pub(super) const SMOOTH_RANGE: (f64, f64) = (200.0, 20_000.0);
pub(super) const SMOOTH_DEFAULT: f64 = 20_000.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// The smoothing filter reads as open from here.
pub(super) const SMOOTH_OPEN: f64 = 19_900.0;
/// Q of the smoothing low-pass.
pub(super) const SMOOTH_Q: f64 = 0.707;
/// Most a held sample's length may change at full jitter, as a share.
pub(super) const JITTER_SPAN: f64 = 0.9;
/// Seed of the dither and jitter noise.
pub(super) const NOISE_SEED: u32 = 0x5eed_c0de;

/// Editor picture: the test tone's frequency, the cycles shown, and the
/// points drawn, enough to show each held step.
pub(super) const PICTURE_TONE_HZ: f64 = 440.0;
pub(super) const PICTURE_CYCLES: f64 = 2.0;
pub(super) const PICTURE_POINTS: usize = 480;
