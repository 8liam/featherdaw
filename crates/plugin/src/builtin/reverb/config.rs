//! Reverb constants.

/// Registry id.
pub const REVERB_ID: &str = "openstudio.reverb";
/// Menu name.
pub(super) const NAME: &str = "Reverb";

/// Parameter ids. Saved in projects: never renumber.
pub(in crate::builtin) const SIZE: u32 = 0;
pub(in crate::builtin) const DECAY: u32 = 1;
pub(super) const DAMPING: u32 = 2;
pub(super) const PREDELAY: u32 = 3;
pub(super) const WIDTH: u32 = 4;
pub(in crate::builtin) const MIX: u32 = 5;
pub(super) const PREDELAY_SYNC: u32 = 6;
pub(super) const DIFFUSION: u32 = 7;
pub(super) const MOD_DEPTH: u32 = 8;
pub(super) const MOD_RATE: u32 = 9;
pub(super) const LOW_DAMPING: u32 = 10;
pub(super) const EARLY: u32 = 11;
pub(super) const LATE: u32 = 12;
pub(super) const FREEZE: u32 = 13;

/// Parameter names.
pub(super) const SIZE_NAME: &str = "Size";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const DAMPING_NAME: &str = "Damping";
pub(super) const PREDELAY_NAME: &str = "Predelay";
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const PREDELAY_SYNC_NAME: &str = "Predelay sync";
pub(super) const DIFFUSION_NAME: &str = "Diffusion";
pub(super) const MOD_DEPTH_NAME: &str = "Mod depth";
pub(super) const MOD_RATE_NAME: &str = "Mod rate";
pub(super) const LOW_DAMPING_NAME: &str = "Low damping";
pub(super) const EARLY_NAME: &str = "Early";
pub(super) const LATE_NAME: &str = "Late";
pub(super) const FREEZE_NAME: &str = "Freeze";

/// Ranges and defaults.
pub(super) const SIZE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SIZE_DEFAULT: f64 = 0.5;
pub(super) const DECAY_RANGE: (f64, f64) = (100.0, 20_000.0);
pub(super) const DECAY_DEFAULT: f64 = 2_500.0;
pub(super) const DAMPING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DAMPING_DEFAULT: f64 = 0.5;
pub(super) const PREDELAY_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const PREDELAY_DEFAULT: f64 = 10.0;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.3;

/// Comb filter lengths at 44.1 kHz.
pub(super) const COMB_LENGTHS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// All-pass lengths at 44.1 kHz.
pub(super) const ALLPASS_LENGTHS: [usize; 4] = [556, 441, 341, 225];
/// Extra frames on the right channel's lines at 44.1 kHz.
pub(super) const STEREO_SPREAD: usize = 23;
/// The rate the tunings above are written for.
pub(super) const TUNING_RATE: f64 = 44_100.0;
/// Diffusion is the feedback of the all-pass stages.
pub(super) const DIFFUSION_RANGE: (f64, f64) = (0.0, 0.8);
pub(super) const DIFFUSION_DEFAULT: f64 = 0.5;
pub(super) const PREDELAY_SYNC_DEFAULT: usize = 0;
/// Longest synced predelay, in ms, for allocation.
pub(super) const PREDELAY_SYNC_MAX_MS: f64 = 2_000.0;
pub(super) const MOD_DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MOD_DEPTH_DEFAULT: f64 = 0.0;
pub(super) const MOD_RATE_RANGE: (f64, f64) = (0.1, 5.0);
pub(super) const MOD_RATE_DEFAULT: f64 = 0.7;
/// Comb length swing at full modulation depth, in ms.
pub(super) const MOD_SWING_MS: f64 = 1.5;
/// How much of the band below `LOW_DAMPING_HZ` each loop loses.
pub(super) const LOW_DAMPING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const LOW_DAMPING_DEFAULT: f64 = 0.0;
pub(super) const LOW_DAMPING_HZ: f64 = 250.0;
/// Share of the low band a loop keeps at full low damping.
pub(super) const LOW_DAMPING_MAX: f32 = 0.5;
pub(super) const EARLY_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const EARLY_DEFAULT: f64 = 0.0;
pub(super) const LATE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const LATE_DEFAULT: f64 = 1.0;
/// Early reflection taps at size 0.5: delay after the predelay in ms and
/// gain, per channel.
pub(super) const EARLY_TAPS: [[(f64, f32); 6]; 2] = [
    [
        (4.3, 0.84),
        (11.7, 0.62),
        (19.1, 0.5),
        (27.9, 0.37),
        (38.3, 0.28),
        (51.2, 0.2),
    ],
    [
        (6.1, 0.8),
        (13.9, 0.6),
        (22.4, 0.47),
        (31.0, 0.35),
        (42.7, 0.26),
        (55.6, 0.19),
    ],
];
/// Longest early tap at the largest size, in ms, for allocation.
pub(super) const EARLY_MAX_MS: f64 = 60.0 * SIZE_SCALE_MAX;
/// Size 0 and 1 scale the line lengths by `SIZE_SCALE_MIN` and
/// `SIZE_SCALE_MIN + 1`.
pub(super) const SIZE_SCALE_MIN: f64 = 0.5;
/// Longest scale, for allocation.
pub(super) const SIZE_SCALE_MAX: f64 = SIZE_SCALE_MIN + 1.0;
/// Damping reaches this one-pole coefficient at full damping.
pub(super) const DAMPING_MAX_COEF: f32 = 0.9;
