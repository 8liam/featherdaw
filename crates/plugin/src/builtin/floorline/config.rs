//! Floorline constants.

/// Registry id.
pub const FLOORLINE_ID: &str = "openstudio.floorline";
/// Menu name.
pub(super) const NAME: &str = "Floorline";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const SPLIT: u32 = 0;
pub(super) const MONO_SUB: u32 = 1;
pub(super) const DRIVE: u32 = 2;
pub(super) const SHAPE: u32 = 3;
pub(super) const BIAS: u32 = 4;
pub(super) const TONE: u32 = 5;
pub(super) const WIDTH: u32 = 6;
pub(super) const OVERSAMPLING: u32 = 7;
pub(super) const SUB_LEVEL: u32 = 8;
pub(super) const HIGH_LEVEL: u32 = 9;
pub(super) const OUTPUT: u32 = 10;
pub(super) const MIX: u32 = 11;

/// Parameter names.
pub(super) const SPLIT_NAME: &str = "Split";
pub(super) const MONO_SUB_NAME: &str = "Mono sub";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const SHAPE_NAME: &str = "Shape";
pub(super) const BIAS_NAME: &str = "Bias";
pub(super) const TONE_NAME: &str = "Tone";
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const OVERSAMPLING_NAME: &str = "Oversampling";
pub(super) const SUB_LEVEL_NAME: &str = "Sub level";
pub(super) const HIGH_LEVEL_NAME: &str = "High level";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";

/// Shaper labels, in value order.
pub(super) const SHAPE_LABELS: [&str; 6] = ["Soft", "Hard", "Fold", "Asym", "Tube", "Bitty"];
pub(super) const SOFT: u32 = 0;
pub(super) const HARD: u32 = 1;
pub(super) const FOLD: u32 = 2;
pub(super) const ASYM: u32 = 3;
pub(super) const TUBE: u32 = 4;
pub(super) const BITTY: u32 = 5;
pub(super) const SHAPE_DEFAULT: usize = SOFT as usize;

/// Oversampling choices, in menu order.
pub(super) const OVERSAMPLING_LABELS: [&str; 3] = ["Off", "2x", "4x"];
pub(super) const OVERSAMPLING_DEFAULT: usize = 1;

/// Ranges and defaults.
pub(super) const SPLIT_RANGE: (f64, f64) = (40.0, 300.0);
pub(super) const SPLIT_DEFAULT: f64 = 110.0;
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 48.0);
pub(super) const DRIVE_DEFAULT: f64 = 18.0;
pub(super) const BIAS_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const BIAS_DEFAULT: f64 = 0.0;
pub(super) const TONE_RANGE: (f64, f64) = (1_000.0, 20_000.0);
pub(super) const TONE_DEFAULT: f64 = 20_000.0;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 2.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const LEVEL_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const LEVEL_DEFAULT: f64 = 0.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// The tone filter reads as open from here.
pub(super) const TONE_OPEN: f64 = 19_900.0;
/// Q of the tone low-pass.
pub(super) const TONE_Q: f64 = 0.707;
/// Where the asymmetric shaper's negative half flattens out.
pub(super) const ASYM_NEGATIVE_CEILING: f32 = 0.4;
/// Curve of the tube shaper's negative half.
pub(super) const TUBE_NEGATIVE_KNEE: f32 = 1.0;
/// Steps per polarity of the bitty shaper.
pub(super) const BITTY_LEVELS: f32 = 8.0;
/// Frames the band delay lines hold. Must exceed the 4x oversampling
/// round trip.
pub(super) const DELAY_FRAMES: usize = 64;
