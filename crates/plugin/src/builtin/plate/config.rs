//! Plate constants.

/// Registry id.
pub const PLATE_ID: &str = "openstudio.plate";
/// Menu name.
pub(super) const NAME: &str = "Plate";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const PREDELAY: u32 = 0;
pub(super) const DECAY: u32 = 1;
pub(super) const DAMPING: u32 = 2;
pub(super) const MODULATION: u32 = 3;
pub(super) const WIDTH: u32 = 4;
pub(super) const MIX: u32 = 5;

/// Parameter names.
pub(super) const PREDELAY_NAME: &str = "Predelay";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const DAMPING_NAME: &str = "Damping";
pub(super) const MODULATION_NAME: &str = "Modulation";
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const PREDELAY_RANGE: (f64, f64) = (0.0, 250.0);
pub(super) const PREDELAY_DEFAULT: f64 = 10.0;
pub(super) const DECAY_RANGE: (f64, f64) = (200.0, 20_000.0);
pub(super) const DECAY_DEFAULT: f64 = 2_200.0;
pub(super) const DAMPING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DAMPING_DEFAULT: f64 = 0.3;
pub(super) const MODULATION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MODULATION_DEFAULT: f64 = 0.3;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.3;

/// The rate the line lengths below are written for.
pub(super) const TUNING_RATE: f64 = 29_761.0;
/// Input diffusers: lengths and gains.
pub(super) const INPUT_DIFFUSERS: [(usize, f32); 4] =
    [(142, 0.75), (107, 0.75), (379, 0.625), (277, 0.625)];
/// One-pole coefficient of the input band limit: near one keeps it bright.
pub(super) const BANDWIDTH: f32 = 0.9995;

/// One half of the tank: a swung all-pass, a delay, the damping and the
/// decay gain, a second all-pass and a second delay, then the decay gain
/// again before the other half.
#[derive(Debug, Clone, Copy)]
pub(super) struct HalfTuning {
    pub(super) swung: usize,
    pub(super) first: usize,
    pub(super) settled: usize,
    pub(super) second: usize,
}

pub(super) const HALVES: [HalfTuning; 2] = [
    HalfTuning {
        swung: 672,
        first: 4_453,
        settled: 1_800,
        second: 3_720,
    },
    HalfTuning {
        swung: 908,
        first: 4_217,
        settled: 2_656,
        second: 3_163,
    },
];
/// All-pass gains in the tank. The swung one is negative, as in the
/// original figure.
pub(super) const SWUNG_GAIN: f32 = -0.7;
pub(super) const SETTLED_GAIN: f32 = 0.5;
/// Swing of the first all-pass at full modulation, in frames at the
/// tuning rate, and the rate of the swing.
pub(super) const SWING_FRAMES: f64 = 24.0;
pub(super) const SWING_HZ: f64 = 0.9;
/// Frames of input smeared at a time, before they enter the tank.
pub(super) const CHUNK: usize = 64;
/// Damping reaches this one-pole coefficient at full damping.
pub(super) const DAMPING_MAX_COEF: f32 = 0.85;

/// Where in the tank a tap reads, by line.
#[derive(Debug, Clone, Copy)]
pub(super) enum Line {
    First,
    Settled,
    Second,
}

/// An output tap: the half, the line, frames back at the tuning rate, and
/// the sign.
pub(super) type Tap = (usize, Line, usize, f32);

/// Output taps of each side, spread over both halves so each side hears
/// the whole tank.
pub(super) const TAPS: [[Tap; 7]; 2] = [
    [
        (1, Line::First, 266, 1.0),
        (1, Line::First, 2_974, 1.0),
        (1, Line::Settled, 1_913, -1.0),
        (1, Line::Second, 1_996, 1.0),
        (0, Line::First, 1_990, -1.0),
        (0, Line::Settled, 187, -1.0),
        (0, Line::Second, 1_066, -1.0),
    ],
    [
        (0, Line::First, 353, 1.0),
        (0, Line::First, 3_627, 1.0),
        (0, Line::Settled, 1_228, -1.0),
        (0, Line::Second, 2_673, 1.0),
        (1, Line::First, 2_111, -1.0),
        (1, Line::Settled, 335, -1.0),
        (1, Line::Second, 121, -1.0),
    ],
];
/// Gain of the summed taps.
pub(super) const OUTPUT_GAIN: f32 = 0.6;

/// Editor picture: decibels of the drawn tail's start.
pub(super) const PICTURE_START_DB: f64 = 0.0;
/// Trips round the tank the tone picture stacks.
pub(super) const TRIPS_DRAWN: i32 = 4;
