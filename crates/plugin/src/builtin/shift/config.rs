//! Shift constants.

/// Registry id.
pub const SHIFT_ID: &str = "openstudio.shift";
/// Menu name.
pub(super) const NAME: &str = "Shift";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const MIX: u32 = 0;
pub(super) const TIME_PRESET: u32 = 1;
pub(super) const VOLUME_PRESET: u32 = 2;
pub(super) const TIME_LENGTH: u32 = 3;
pub(super) const VOLUME_LENGTH: u32 = 4;
pub(super) const ATTACK: u32 = 5;
pub(super) const RELEASE: u32 = 6;
pub(super) const CROSSFADE: u32 = 7;
pub(super) const TIME_TENSION: u32 = 8;
pub(super) const VOLUME_TENSION: u32 = 9;
pub(super) const TIME_POINTS: u32 = 10;
pub(super) const VOLUME_POINTS: u32 = 11;
/// First id of the custom time points: X, Y and Tension of each point in turn.
pub(super) const TIME_POINT_BASE: u32 = 16;
/// First id of the custom volume points, laid out like the time points.
pub(super) const VOLUME_POINT_BASE: u32 = 48;
/// Ids per custom point: X, Y, Tension.
pub(super) const IDS_PER_POINT: u32 = 3;
/// Offsets inside one point's ids.
pub(super) const POINT_X: u32 = 0;
pub(super) const POINT_Y: u32 = 1;
pub(super) const POINT_TENSION: u32 = 2;

/// Parameter names.
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const TIME_PRESET_NAME: &str = "Time Shape";
pub(super) const VOLUME_PRESET_NAME: &str = "Volume Shape";
pub(super) const TIME_LENGTH_NAME: &str = "Time Length";
pub(super) const VOLUME_LENGTH_NAME: &str = "Volume Length";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const CROSSFADE_NAME: &str = "Crossfade";
pub(super) const TIME_TENSION_NAME: &str = "Time Tension";
pub(super) const VOLUME_TENSION_NAME: &str = "Volume Tension";
pub(super) const TIME_POINTS_NAME: &str = "Time Points";
pub(super) const VOLUME_POINTS_NAME: &str = "Volume Points";
/// Prefixes of the custom point names, as in "Time 3 X".
pub(super) const TIME_POINT_PREFIX: &str = "Time";
pub(super) const VOLUME_POINT_PREFIX: &str = "Volume";
pub(super) const POINT_X_SUFFIX: &str = "X";
pub(super) const POINT_Y_SUFFIX: &str = "Y";
pub(super) const POINT_TENSION_SUFFIX: &str = "Tension";

/// Label of preset slot 0, which plays the custom points.
pub(super) const CUSTOM_LABEL: &str = "Custom";
/// Preset slot that plays the custom points.
pub(super) const CUSTOM_SLOT: usize = 0;

/// Cycle lengths: one label and its length in beats, or in bars when the
/// flag is set.
pub(super) const LENGTHS: [(&str, f64, bool); 6] = [
    ("1/16", 0.25, false),
    ("1/8", 0.5, false),
    ("1/4", 1.0, false),
    ("1/2", 2.0, false),
    ("1 bar", 1.0, true),
    ("2 bars", 2.0, true),
];
/// Default cycle: one bar.
pub(super) const LENGTH_DEFAULT: usize = 4;

/// Ranges and defaults.
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.0, 100.0);
pub(super) const ATTACK_DEFAULT: f64 = 1.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const RELEASE_DEFAULT: f64 = 3.0;
pub(super) const CROSSFADE_RANGE: (f64, f64) = (0.0, 50.0);
pub(super) const CROSSFADE_DEFAULT: f64 = 4.0;
pub(super) const TENSION_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const TENSION_DEFAULT: f64 = 0.0;
pub(super) const UNIT_RANGE: (f64, f64) = (0.0, 1.0);

/// Custom points per envelope.
pub(super) const CUSTOM_POINTS: usize = 8;
pub(super) const POINTS_RANGE: (f64, f64) = (2.0, CUSTOM_POINTS as f64);
pub(super) const POINTS_DEFAULT: f64 = CUSTOM_POINTS as f64;

/// Most breakpoints in one shape, presets included.
pub(super) const SHAPE_CAPACITY: usize = 64;
/// Tension 1.0 bends a segment into `t^(2^TENSION_OCTAVES)`.
pub(super) const TENSION_OCTAVES: f32 = 3.0;
/// Below this a tension counts as straight.
pub(super) const TENSION_EPSILON: f32 = 1.0e-4;

/// Tempo and meter used when the host sends none.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
pub(super) const FALLBACK_BEATS_PER_BAR: u8 = 4;
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Seconds of audio the record buffer holds: two 4/4 bars at 40 BPM. Longer
/// cycles (slower tempos, longer bars) are cut to fit.
pub(super) const BUFFER_SECONDS: f64 = 12.0;
/// Extra frames for interpolation at the far end of the buffer.
pub(super) const BUFFER_GUARD: usize = 4;
/// A read position that moves more than this many frames in one frame is a
/// jump, and is crossfaded.
pub(super) const JUMP_FRAMES: f64 = 8.0;

/// Step gate ids, appended after the custom volume points.
pub(super) const GATE: u32 = 72;
pub(super) const GATE_STEPS: u32 = 73;
pub(super) const GATE_RATE: u32 = 74;
pub(super) const GATE_DEPTH: u32 = 75;
pub(super) const GATE_SWING: u32 = 76;
/// First id of the gate steps: On and Level of each step in turn.
pub(super) const GATE_STEP_BASE: u32 = 80;
/// Ids per gate step: On, Level.
pub(super) const IDS_PER_STEP: u32 = 2;
/// Offsets inside one step's ids.
pub(super) const STEP_ON: u32 = 0;
pub(super) const STEP_LEVEL: u32 = 1;

/// Step gate names.
pub(super) const GATE_NAME: &str = "Gate";
pub(super) const GATE_STEPS_NAME: &str = "Gate Steps";
pub(super) const GATE_RATE_NAME: &str = "Gate Rate";
pub(super) const GATE_DEPTH_NAME: &str = "Gate Depth";
pub(super) const GATE_SWING_NAME: &str = "Gate Swing";
/// Prefix and suffixes of the step names, as in "Step 3 Level".
pub(super) const STEP_PREFIX: &str = "Step";
pub(super) const STEP_ON_SUFFIX: &str = "On";
pub(super) const STEP_LEVEL_SUFFIX: &str = "Level";

/// Most gate steps.
pub(super) const GATE_MAX_STEPS: usize = 32;
/// Off by default, so old projects sound as they did.
pub(super) const GATE_DEFAULT: bool = false;
pub(super) const GATE_STEPS_RANGE: (f64, f64) = (1.0, GATE_MAX_STEPS as f64);
pub(super) const GATE_STEPS_DEFAULT: f64 = 16.0;
/// Step lengths: one label and its length in beats.
pub(super) const GATE_RATES: [(&str, f64); 6] = [
    ("1/8", 0.5),
    ("1/16", 0.25),
    ("1/32", 0.125),
    ("1/8T", 1.0 / 3.0),
    ("1/16T", 1.0 / 6.0),
    ("1/32T", 1.0 / 12.0),
];
/// Default step: a sixteenth.
pub(super) const GATE_RATE_DEFAULT: usize = 1;
pub(super) const GATE_DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const GATE_DEPTH_DEFAULT: f64 = 1.0;
/// Swing delays every second step by up to half a step.
pub(super) const GATE_SWING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const GATE_SWING_DEFAULT: f64 = 0.0;
pub(super) const GATE_SWING_SPAN: f64 = 0.5;
pub(super) const STEP_LEVEL_DEFAULT: f64 = 1.0;
