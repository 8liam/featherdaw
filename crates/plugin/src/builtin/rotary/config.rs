//! Rotary constants.

/// Registry id.
pub const ROTARY_ID: &str = "openstudio.rotary";
/// Menu name.
pub(super) const NAME: &str = "Rotary";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const FAST: u32 = 0;
pub(super) const HORN_SLOW: u32 = 1;
pub(super) const HORN_FAST: u32 = 2;
pub(super) const HORN_RAMP: u32 = 3;
pub(super) const DRUM_SLOW: u32 = 4;
pub(super) const DRUM_FAST: u32 = 5;
pub(super) const DRUM_RAMP: u32 = 6;
pub(super) const CROSSOVER: u32 = 7;
pub(super) const BALANCE: u32 = 8;
pub(super) const DOPPLER: u32 = 9;
pub(super) const AMPLITUDE: u32 = 10;
pub(super) const DISTANCE: u32 = 11;
pub(super) const SPREAD: u32 = 12;
pub(super) const DRIVE: u32 = 13;
pub(super) const MIX: u32 = 14;
pub(super) const OUTPUT: u32 = 15;

/// Parameter names.
pub(super) const FAST_NAME: &str = "Fast";
pub(super) const HORN_SLOW_NAME: &str = "Horn slow";
pub(super) const HORN_FAST_NAME: &str = "Horn fast";
pub(super) const HORN_RAMP_NAME: &str = "Horn ramp";
pub(super) const DRUM_SLOW_NAME: &str = "Drum slow";
pub(super) const DRUM_FAST_NAME: &str = "Drum fast";
pub(super) const DRUM_RAMP_NAME: &str = "Drum ramp";
pub(super) const CROSSOVER_NAME: &str = "Crossover";
pub(super) const BALANCE_NAME: &str = "Balance";
pub(super) const DOPPLER_NAME: &str = "Doppler";
pub(super) const AMPLITUDE_NAME: &str = "Amplitude";
pub(super) const DISTANCE_NAME: &str = "Distance";
pub(super) const SPREAD_NAME: &str = "Spread";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Ranges and defaults. Speeds are rotations per second.
pub(super) const SLOW_RANGE: (f64, f64) = (0.1, 2.0);
pub(super) const FAST_RANGE: (f64, f64) = (2.0, 10.0);
pub(super) const HORN_SLOW_DEFAULT: f64 = 0.8;
pub(super) const HORN_FAST_DEFAULT: f64 = 6.8;
pub(super) const DRUM_SLOW_DEFAULT: f64 = 0.7;
pub(super) const DRUM_FAST_DEFAULT: f64 = 5.9;
/// Ramp: time constant of the spin-up, in ms. The light horn gets there
/// quickly, the heavy drum takes seconds.
pub(super) const RAMP_RANGE: (f64, f64) = (50.0, 8_000.0);
pub(super) const HORN_RAMP_DEFAULT: f64 = 700.0;
pub(super) const DRUM_RAMP_DEFAULT: f64 = 3_000.0;
pub(super) const CROSSOVER_RANGE: (f64, f64) = (200.0, 3_000.0);
pub(super) const CROSSOVER_DEFAULT: f64 = 800.0;
pub(super) const BALANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const BALANCE_DEFAULT: f64 = 0.5;
pub(super) const DOPPLER_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DOPPLER_DEFAULT: f64 = 0.6;
pub(super) const AMPLITUDE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const AMPLITUDE_DEFAULT: f64 = 0.6;
pub(super) const DISTANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DISTANCE_DEFAULT: f64 = 0.3;
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SPREAD_DEFAULT: f64 = 0.8;
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;

/// A rotor slows down this much more gently than it speeds up.
pub(super) const BRAKE_RATIO: f64 = 1.4;
/// Fixed delay both rotors swing around, in ms. The dry path reads the
/// same delay, and it is reported as latency.
pub(super) const CENTRE_MS: f64 = 1.5;
/// Doppler swing at full Doppler, in ms: the horn mouth travels further.
pub(super) const HORN_SWING_MS: f64 = 0.5;
pub(super) const DRUM_SWING_MS: f64 = 0.25;
/// Amplitude swing at full Amplitude and no distance: the horn is far more
/// directional than the drum.
pub(super) const HORN_AM: f64 = 0.75;
pub(super) const DRUM_AM: f64 = 0.4;
/// Share of the amplitude swing lost at full Distance.
pub(super) const DISTANCE_AM_LOSS: f64 = 0.6;
/// Horn high-cut with the mic close and at full Distance.
pub(super) const HORN_CLOSE_HZ: f64 = 14_000.0;
pub(super) const HORN_FAR_HZ: f64 = 4_500.0;
/// Right mic angle behind the left at full Spread, in rotations.
pub(super) const SPREAD_TURN: f64 = 0.5;
/// Filter state below this is zeroed after each block.
pub(super) const FILTER_FLOOR: f64 = 1.0e-20;
/// Seconds the editor's ramp pictures span: fast at the start, slow from
/// halfway.
pub(super) const RAMP_CURVE_SECONDS: f64 = 12.0;
/// Points in the editor's curves.
pub(super) const CURVE_POINTS: usize = 160;
