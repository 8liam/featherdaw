//! Filter constants.

/// Registry id.
pub const FILTER_ID: &str = "openstudio.filter";
/// Menu name.
pub(super) const NAME: &str = "Filter";

/// Parameter ids. Saved in projects: never renumber. The first slot's mode,
/// cutoff and resonance keep the ids of the single filter this used to be.
pub(super) const MODE: u32 = 0;
pub(super) const CUTOFF: u32 = 1;
pub(super) const RESONANCE: u32 = 2;
pub(super) const DRIVE: u32 = 3;
pub(super) const SLOTS: u32 = 4;
pub(super) const MIX: u32 = 5;

/// Slot `s` parameters are `SLOT_BASE + s * SLOT_STRIDE + offset`. Slot 0
/// uses `MODE`, `CUTOFF` and `RESONANCE` instead of the first three offsets.
pub(super) const SLOT_BASE: u32 = 100;
pub(super) const SLOT_STRIDE: u32 = 20;
pub(super) const SLOT_MODE: u32 = 0;
pub(super) const SLOT_CUTOFF: u32 = 1;
pub(super) const SLOT_RESONANCE: u32 = 2;
pub(super) const ENV_AMOUNT: u32 = 3;
pub(super) const ENV_ATTACK: u32 = 4;
pub(super) const ENV_RELEASE: u32 = 5;
pub(super) const LFO_AMOUNT: u32 = 6;
pub(super) const LFO_RATE: u32 = 7;
pub(super) const LFO_SYNC: u32 = 8;
/// Number of filter slots.
pub(super) const SLOT_COUNT: usize = 4;

/// Parameter names.
pub(super) const MODE_NAME: &str = "Mode";
pub(super) const CUTOFF_NAME: &str = "Cutoff";
pub(super) const RESONANCE_NAME: &str = "Resonance";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const SLOTS_NAME: &str = "Slots";
pub(super) const MIX_NAME: &str = "Mix";

/// Names of one slot's parameters, in offset order from `SLOT_MODE`.
macro_rules! slot_names {
    ($slot:literal) => {
        [
            concat!("Slot ", $slot, " mode"),
            concat!("Slot ", $slot, " cutoff"),
            concat!("Slot ", $slot, " resonance"),
            concat!("Slot ", $slot, " env amount"),
            concat!("Slot ", $slot, " env attack"),
            concat!("Slot ", $slot, " env release"),
            concat!("Slot ", $slot, " LFO amount"),
            concat!("Slot ", $slot, " LFO rate"),
            concat!("Slot ", $slot, " LFO sync"),
        ]
    };
}
pub(super) const SLOT_NAMES: [[&str; 9]; SLOT_COUNT] = [
    slot_names!("1"),
    slot_names!("2"),
    slot_names!("3"),
    slot_names!("4"),
];

/// Mode labels, in value order.
pub(super) const MODE_LABELS: [&str; 4] = ["Low-pass", "High-pass", "Band-pass", "Notch"];
pub(super) const LOW_PASS: u32 = 0;
pub(super) const HIGH_PASS: u32 = 1;
pub(super) const BAND_PASS: u32 = 2;
pub(super) const NOTCH: u32 = 3;

/// Ranges and defaults.
pub(super) const CUTOFF_RANGE: (f64, f64) = (20.0, 20_000.0);
pub(super) const CUTOFF_DEFAULT: f64 = 1_000.0;
pub(super) const RESONANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const RESONANCE_DEFAULT: f64 = 0.3;
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 0.0;
pub(super) const SLOTS_RANGE: (f64, f64) = (1.0, SLOT_COUNT as f64);
pub(super) const SLOTS_DEFAULT: f64 = 1.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
/// Mode and cutoff of each slot at rest. The first is the old single filter.
pub(super) const SLOT_DEFAULTS: [(u32, f64); SLOT_COUNT] = [
    (LOW_PASS, CUTOFF_DEFAULT),
    (HIGH_PASS, 120.0),
    (BAND_PASS, 2_000.0),
    (LOW_PASS, 8_000.0),
];
/// Cutoff swing from the input envelope, in octaves at full level.
pub(super) const ENV_AMOUNT_RANGE: (f64, f64) = (-6.0, 6.0);
pub(super) const ENV_AMOUNT_DEFAULT: f64 = 0.0;
pub(super) const ENV_ATTACK_RANGE: (f64, f64) = (0.5, 500.0);
pub(super) const ENV_ATTACK_DEFAULT: f64 = 5.0;
pub(super) const ENV_RELEASE_RANGE: (f64, f64) = (5.0, 3_000.0);
pub(super) const ENV_RELEASE_DEFAULT: f64 = 200.0;
/// Input level that gives the full envelope swing.
pub(super) const ENV_FULL_LEVEL: f32 = 0.5;
/// Cutoff swing of the LFO, in octaves either way.
pub(super) const LFO_AMOUNT_RANGE: (f64, f64) = (0.0, 4.0);
pub(super) const LFO_AMOUNT_DEFAULT: f64 = 0.0;
pub(super) const LFO_RATE_RANGE: (f64, f64) = (0.05, 20.0);
pub(super) const LFO_RATE_DEFAULT: f64 = 1.0;
pub(super) const LFO_SYNC_DEFAULT: usize = 0;

/// Damping at zero resonance (Q of one half) and at full resonance.
pub(super) const DAMPING_MAX: f32 = 2.0;
pub(super) const DAMPING_MIN: f32 = 0.04;
/// Drive below this many decibels fades in from clean.
pub(super) const DRIVE_FADE_DB: f32 = 1.0;
