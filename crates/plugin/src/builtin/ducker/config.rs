//! Ducker constants.

/// Registry id.
pub const DUCKER_ID: &str = "openstudio.ducker";
/// Menu name.
pub(super) const NAME: &str = "Ducker";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const MODE: u32 = 0;
pub(super) const RATE: u32 = 1;
pub(super) const SHAPE: u32 = 2;
pub(super) const DEPTH: u32 = 3;
pub(super) const TENSION: u32 = 4;
pub(super) const OFFSET: u32 = 5;
pub(super) const ATTACK: u32 = 6;
pub(super) const RELEASE: u32 = 7;
pub(super) const THRESHOLD: u32 = 8;
/// First custom point id; each point has a time then a level.
pub(super) const POINT_BASE: u32 = 10;
/// Ids per custom point.
pub(super) const POINT_STRIDE: u32 = 2;

/// Parameter names.
pub(super) const MODE_NAME: &str = "Trigger";
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const SHAPE_NAME: &str = "Shape";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const TENSION_NAME: &str = "Tension";
pub(super) const OFFSET_NAME: &str = "Offset";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const THRESHOLD_NAME: &str = "Threshold";
/// Time and level names of each custom point.
pub(super) const POINT_NAMES: [[&str; 2]; CUSTOM_POINTS] = [
    ["Point 1 time", "Point 1 level"],
    ["Point 2 time", "Point 2 level"],
    ["Point 3 time", "Point 3 level"],
    ["Point 4 time", "Point 4 level"],
];

/// What starts each cycle: the song's beat grid, or hits on the sidechain.
pub(super) const MODE_LABELS: &[&str] = &["Tempo", "Sidechain"];
/// Index of the sidechain trigger in `MODE_LABELS`.
pub(super) const MODE_SIDECHAIN: usize = 1;

/// Cycle lengths.
pub(super) const RATE_LABELS: &[&str] = &[
    "2/1", "1/1", "1/2", "1/4", "1/8", "1/16", "1/2T", "1/4T", "1/8T", "1/4D", "1/8D",
];
/// Length of each rate in beats (quarter notes).
pub(super) const RATE_BEATS: [f64; 11] = [
    8.0,
    4.0,
    2.0,
    1.0,
    0.5,
    0.25,
    4.0 / 3.0,
    2.0 / 3.0,
    1.0 / 3.0,
    1.5,
    0.75,
];
/// One cycle a beat.
pub(super) const RATE_DEFAULT: usize = 3;

/// Duck shapes, drawn over one cycle.
pub(super) const SHAPE_LABELS: &[&str] = &["Pump", "Smooth", "Gate", "Ramp", "Custom"];
pub(super) const SHAPE_PUMP: usize = 0;
pub(super) const SHAPE_SMOOTH: usize = 1;
pub(super) const SHAPE_GATE: usize = 2;
pub(super) const SHAPE_RAMP: usize = 3;
pub(super) const SHAPE_CUSTOM: usize = 4;

/// Ranges and defaults.
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 1.0;
pub(super) const TENSION_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const TENSION_DEFAULT: f64 = 0.0;
pub(super) const OFFSET_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const OFFSET_DEFAULT: f64 = 0.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.0, 50.0);
pub(super) const ATTACK_DEFAULT: f64 = 0.5;
pub(super) const RELEASE_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const RELEASE_DEFAULT: f64 = 5.0;
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-60.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -30.0;
pub(super) const POINT_RANGE: (f64, f64) = (0.0, 1.0);

/// Custom points.
pub(super) const CUSTOM_POINTS: usize = 4;
/// Default custom points as (time, level): a pump with a slow tail.
pub(super) const POINT_DEFAULTS: [[f64; 2]; CUSTOM_POINTS] =
    [[0.0, 0.0], [0.1, 0.35], [0.4, 0.85], [0.75, 1.0]];

/// Share of the cycle the pump takes to come back up.
pub(super) const PUMP_RECOVERY: f32 = 0.8;
/// Curvature of the pump's recovery at zero tension, as an exponent.
pub(super) const PUMP_CURVE: f32 = 2.0;
/// Share of the cycle the gate holds down at zero tension.
pub(super) const GATE_LENGTH: f32 = 0.4;
/// How far tension moves the gate's length, as a share of the cycle.
pub(super) const GATE_TENSION_SPAN: f32 = 0.3;
/// Shortest and longest gate, as a share of the cycle.
pub(super) const GATE_LIMITS: (f32, f32) = (0.05, 0.95);
/// Octaves of curve exponent one unit of tension moves.
pub(super) const TENSION_OCTAVES: f32 = 1.5;

/// Tempo assumed when the host gives none.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
/// The key must fall this far under the threshold before it can trigger again.
pub(super) const REARM_DB: f32 = 6.0;
/// Release of the key follower, in ms. Its attack is instant.
pub(super) const KEY_RELEASE_MS: f64 = 20.0;
/// Meter names.
pub(super) const METER_LABELS: &[&str] = &["Gain"];
/// Points in the editor's duck curve.
pub(super) const CURVE_POINTS: usize = 128;
