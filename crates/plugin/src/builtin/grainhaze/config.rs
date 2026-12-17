//! Grain Haze constants.

/// Registry id.
pub const GRAINHAZE_ID: &str = "openstudio.grainhaze";
/// Menu name.
pub(super) const NAME: &str = "Grain Haze";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const BUFFER: u32 = 0;
pub(super) const SIZE: u32 = 1;
pub(super) const DENSITY: u32 = 2;
pub(super) const SPREAD: u32 = 3;
pub(super) const PITCH: u32 = 4;
pub(super) const RANDOM_PITCH: u32 = 5;
pub(super) const SCALE: u32 = 6;
pub(super) const REVERSE: u32 = 7;
pub(super) const FREEZE: u32 = 8;
pub(super) const FEEDBACK: u32 = 9;
pub(super) const STEREO: u32 = 10;
pub(super) const WINDOW: u32 = 11;
pub(super) const MIX: u32 = 12;
/// Number of parameters.
pub(super) const PARAM_COUNT: usize = 13;

/// Parameter names.
pub(super) const BUFFER_NAME: &str = "Buffer";
pub(super) const SIZE_NAME: &str = "Grain Size";
pub(super) const DENSITY_NAME: &str = "Density";
pub(super) const SPREAD_NAME: &str = "Position Spread";
pub(super) const PITCH_NAME: &str = "Pitch";
pub(super) const RANDOM_PITCH_NAME: &str = "Random Pitch";
pub(super) const SCALE_NAME: &str = "Scale Lock";
pub(super) const REVERSE_NAME: &str = "Reverse";
pub(super) const FREEZE_NAME: &str = "Freeze";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const STEREO_NAME: &str = "Stereo Spread";
pub(super) const WINDOW_NAME: &str = "Window";
pub(super) const MIX_NAME: &str = "Mix";

/// Scale lock choices, in value order.
pub(super) const SCALE_LABELS: [&str; 5] = ["Off", "Major", "Minor", "Pentatonic", "Chromatic"];
pub(super) const SCALE_OFF: usize = 0;
pub(super) const SCALE_MAJOR: usize = 1;
pub(super) const SCALE_MINOR: usize = 2;
pub(super) const SCALE_PENTATONIC: usize = 3;
pub(super) const SCALE_CHROMATIC: usize = 4;
/// Semitones from the input's pitch that each scale allows, within an
/// octave.
pub(super) const MAJOR_STEPS: &[i32] = &[0, 2, 4, 5, 7, 9, 11];
pub(super) const MINOR_STEPS: &[i32] = &[0, 2, 3, 5, 7, 8, 10];
/// Minor pentatonic.
pub(super) const PENTATONIC_STEPS: &[i32] = &[0, 3, 5, 7, 10];
pub(super) const CHROMATIC_STEPS: &[i32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
/// Semitones in an octave.
pub(super) const OCTAVE: i32 = 12;

/// Ranges and defaults.
pub(super) const BUFFER_RANGE: (f64, f64) = (250.0, 4_000.0);
pub(super) const BUFFER_DEFAULT: f64 = 2_000.0;
pub(super) const SIZE_RANGE: (f64, f64) = (10.0, 500.0);
pub(super) const SIZE_DEFAULT: f64 = 90.0;
/// Grains per second.
pub(super) const DENSITY_RANGE: (f64, f64) = (1.0, 100.0);
pub(super) const DENSITY_DEFAULT: f64 = 16.0;
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 1_000.0);
pub(super) const SPREAD_DEFAULT: f64 = 250.0;
pub(super) const PITCH_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const PITCH_DEFAULT: f64 = 0.0;
pub(super) const RANDOM_PITCH_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const RANDOM_PITCH_DEFAULT: f64 = 0.0;
pub(super) const SCALE_DEFAULT: usize = SCALE_OFF;
pub(super) const REVERSE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const REVERSE_DEFAULT: f64 = 0.2;
pub(super) const FEEDBACK_RANGE: (f64, f64) = (0.0, 0.95);
pub(super) const FEEDBACK_DEFAULT: f64 = 0.0;
pub(super) const STEREO_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const STEREO_DEFAULT: f64 = 0.6;
pub(super) const WINDOW_DEFAULT: usize = 0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.5;

/// Grains alive at once. A grain that finds no free slot is skipped.
pub(super) const GRAINS: usize = 64;
/// The longest buffer, in seconds. The buffer is allocated at this length.
pub(super) const MAX_BUFFER_SECONDS: f64 = BUFFER_RANGE.1 / 1_000.0;
/// Frames kept between a grain's read span and the write head.
pub(super) const GUARD_FRAMES: f64 = 4.0;
/// How far each grain's start time moves at random, as a fraction of the
/// interval between grains.
pub(super) const TIMING_JITTER: f64 = 0.3;
/// The shortest interval between grains, as a fraction of the nominal one.
pub(super) const MIN_INTERVAL: f64 = 0.05;
/// Cutoff of the low-pass in the feedback path.
pub(super) const FEEDBACK_CUTOFF_HZ: f64 = 5_000.0;
/// Seed of the grain randomness. Fixed, so renders repeat exactly.
pub(super) const SEED: u32 = 0x6a2e_51d3;
