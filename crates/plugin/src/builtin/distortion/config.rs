//! Distortion constants.

/// Registry id.
pub const DISTORTION_ID: &str = "openstudio.distortion";
/// Menu name.
pub(super) const NAME: &str = "Distortion";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const SHAPE: u32 = 0;
pub(super) const DRIVE: u32 = 1;
pub(super) const TONE: u32 = 2;
pub(super) const BITS: u32 = 3;
pub(super) const DOWNSAMPLE: u32 = 4;
pub(super) const OVERSAMPLE: u32 = 5;
pub(super) const OUTPUT: u32 = 6;
pub(super) const MIX: u32 = 7;

/// Parameter names.
pub(super) const SHAPE_NAME: &str = "Shape";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const TONE_NAME: &str = "Tone";
pub(super) const BITS_NAME: &str = "Bits";
pub(super) const DOWNSAMPLE_NAME: &str = "Downsample";
pub(super) const OVERSAMPLE_NAME: &str = "Oversample";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";

/// Shaper labels, in value order.
pub(super) const SHAPE_LABELS: [&str; 4] = ["Off", "Soft clip", "Hard clip", "Tube"];
pub(super) const OFF: u32 = 0;
pub(super) const SOFT: u32 = 1;
pub(super) const HARD: u32 = 2;
pub(super) const TUBE: u32 = 3;
pub(super) const SHAPE_DEFAULT: usize = SOFT as usize;

/// Ranges and defaults.
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 40.0);
pub(super) const DRIVE_DEFAULT: f64 = 12.0;
pub(super) const TONE_RANGE: (f64, f64) = (200.0, 20_000.0);
pub(super) const TONE_DEFAULT: f64 = 20_000.0;
pub(super) const BITS_RANGE: (f64, f64) = (1.0, 16.0);
pub(super) const BITS_DEFAULT: f64 = 16.0;
pub(super) const DOWNSAMPLE_RANGE: (f64, f64) = (1.0, 32.0);
pub(super) const DOWNSAMPLE_DEFAULT: f64 = 1.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// The tone filter reads as open from here.
pub(super) const TONE_OPEN: f64 = 19_900.0;
/// Bit depth at which crushing is off.
pub(super) const FULL_BITS: u32 = 16;
/// Curve of the tube shaper's negative half.
pub(super) const TUBE_NEGATIVE_KNEE: f32 = 1.0;
/// Oversampling filters: cutoff as a share of the base rate, and the Q of the
/// two sections of a 4th-order Butterworth.
pub(super) const OVERSAMPLE_CUTOFF_RATIO: f64 = 0.45;
pub(super) const OVERSAMPLE_Q: [f64; 2] = [0.5412, 1.3066];
