//! Stereo tool constants.

/// Registry id.
pub const STEREO_ID: &str = "openstudio.stereo";
/// Menu name.
pub(super) const NAME: &str = "Stereo";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const WIDTH: u32 = 0;
pub(super) const PAN: u32 = 1;
pub(super) const INVERT_LEFT: u32 = 2;
pub(super) const INVERT_RIGHT: u32 = 3;
pub(super) const MONO_BELOW: u32 = 4;
pub(super) const OUTPUT: u32 = 5;
pub(super) const MID_GAIN: u32 = 6;
pub(super) const SIDE_GAIN: u32 = 7;
pub(super) const LOW_WIDTH: u32 = 8;
pub(super) const HIGH_WIDTH: u32 = 9;
pub(super) const WIDTH_SPLIT: u32 = 10;
pub(super) const HAAS: u32 = 11;
pub(super) const PAN_LFO_DEPTH: u32 = 12;
pub(super) const PAN_LFO_RATE: u32 = 13;
pub(super) const PAN_LFO_SYNC: u32 = 14;

/// Parameter names.
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const PAN_NAME: &str = "Pan";
pub(super) const INVERT_LEFT_NAME: &str = "Invert left";
pub(super) const INVERT_RIGHT_NAME: &str = "Invert right";
pub(super) const MONO_BELOW_NAME: &str = "Mono below";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MID_GAIN_NAME: &str = "Mid gain";
pub(super) const SIDE_GAIN_NAME: &str = "Side gain";
pub(super) const LOW_WIDTH_NAME: &str = "Low width";
pub(super) const HIGH_WIDTH_NAME: &str = "High width";
pub(super) const WIDTH_SPLIT_NAME: &str = "Width split";
pub(super) const HAAS_NAME: &str = "Haas delay";
pub(super) const PAN_LFO_DEPTH_NAME: &str = "Pan LFO depth";
pub(super) const PAN_LFO_RATE_NAME: &str = "Pan LFO rate";
pub(super) const PAN_LFO_SYNC_NAME: &str = "Pan LFO sync";

/// Ranges and defaults.
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 2.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const PAN_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const PAN_DEFAULT: f64 = 0.0;
/// Zero turns the mono bass off.
pub(super) const MONO_BELOW_RANGE: (f64, f64) = (0.0, 500.0);
pub(super) const MONO_BELOW_DEFAULT: f64 = 0.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
/// Mono below frequencies under this many hertz count as off.
pub(super) const MONO_BELOW_MIN: f64 = 10.0;
pub(super) const MS_GAIN_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const MS_GAIN_DEFAULT: f64 = 0.0;
/// Side width below and above the split, on top of `Width`.
pub(super) const BAND_WIDTH_RANGE: (f64, f64) = (0.0, 2.0);
pub(super) const BAND_WIDTH_DEFAULT: f64 = 1.0;
pub(super) const WIDTH_SPLIT_RANGE: (f64, f64) = (50.0, 5_000.0);
pub(super) const WIDTH_SPLIT_DEFAULT: f64 = 300.0;
/// Delay of one side in ms: negative delays the left, positive the right.
pub(super) const HAAS_RANGE: (f64, f64) = (-30.0, 30.0);
pub(super) const HAAS_DEFAULT: f64 = 0.0;
pub(super) const PAN_LFO_DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const PAN_LFO_DEPTH_DEFAULT: f64 = 0.0;
pub(super) const PAN_LFO_RATE_RANGE: (f64, f64) = (0.05, 20.0);
pub(super) const PAN_LFO_RATE_DEFAULT: f64 = 1.0;
pub(super) const PAN_LFO_SYNC_DEFAULT: usize = 0;
