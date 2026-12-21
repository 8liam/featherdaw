//! Grit constants.

/// Registry id.
pub const GRIT_ID: &str = "openstudio.grit";
/// Menu name.
pub(super) const NAME: &str = "Grit";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const DRIVE: u32 = 0;
pub(super) const PUNCH: u32 = 1;
pub(super) const SENSITIVITY: u32 = 2;
pub(super) const SHAPE: u32 = 3;
pub(super) const CEILING: u32 = 4;
pub(super) const TONE: u32 = 5;
pub(super) const MIX: u32 = 6;
pub(super) const OUTPUT: u32 = 7;

/// Parameter names.
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const PUNCH_NAME: &str = "Punch";
pub(super) const SENSITIVITY_NAME: &str = "Sensitivity";
pub(super) const SHAPE_NAME: &str = "Shape";
pub(super) const CEILING_NAME: &str = "Ceiling";
pub(super) const TONE_NAME: &str = "Tone";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Clip curves.
pub(super) const SHAPE_LABELS: &[&str] = &["Soft", "Hard", "Warm"];
pub(super) const SHAPE_SOFT: usize = 0;
pub(super) const SHAPE_HARD: usize = 1;
pub(super) const SHAPE_WARM: usize = 2;

/// Ranges and defaults.
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 6.0;
/// Extra drive on transients: below zero lets hits through cleaner, above
/// zero slams them.
pub(super) const PUNCH_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const PUNCH_DEFAULT: f64 = -6.0;
pub(super) const SENSITIVITY_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SENSITIVITY_DEFAULT: f64 = 0.5;
pub(super) const CEILING_RANGE: (f64, f64) = (-18.0, 0.0);
pub(super) const CEILING_DEFAULT: f64 = 0.0;
pub(super) const TONE_RANGE: (f64, f64) = (1_000.0, 20_000.0);
pub(super) const TONE_DEFAULT: f64 = 20_000.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;

/// Transient detector: a fast and a slow follower of the linked input
/// level, in ms. Their gap in dB is the transient.
pub(super) const FAST_ATTACK_MS: f64 = 0.3;
pub(super) const FAST_RELEASE_MS: f64 = 15.0;
pub(super) const SLOW_ATTACK_MS: f64 = 15.0;
pub(super) const SLOW_RELEASE_MS: f64 = 150.0;
/// Gap in dB the followers' ripple on a steady tone stays under (about
/// 1 dB down to 40 Hz). Only the gap above it counts as a transient.
pub(super) const TRANSIENT_FLOOR_DB: f32 = 2.0;
/// Gap in dB that counts as a full transient at full sensitivity.
pub(super) const TRANSIENT_SPAN_DB: f32 = 6.0;
/// The Warm curve's negative half clips at this share of the ceiling.
pub(super) const WARM_NEGATIVE: f32 = 0.7;
/// Meter names: clip reduction, then the drive added on transients.
pub(super) const METER_LABELS: &[&str] = &["Clip", "Punch"];
pub(super) const METER_CLIP: usize = 0;
pub(super) const METER_PUNCH: usize = 1;
/// Filter state below this is zeroed after each block.
pub(super) const FILTER_FLOOR: f64 = 1.0e-20;
/// Points in the editor's transfer curve.
pub(super) const CURVE_POINTS: usize = 96;
/// Levels below this count as silence for the detector and clip meter.
pub(super) const QUIET: f32 = 1.0e-9;
