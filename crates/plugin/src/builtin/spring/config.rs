//! Spring constants.

/// Registry id.
pub const SPRING_ID: &str = "openstudio.spring";
/// Menu name.
pub(super) const NAME: &str = "Spring";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const SPRINGS: u32 = 0;
pub(super) const TENSION: u32 = 1;
pub(super) const DECAY: u32 = 2;
pub(super) const DRIP: u32 = 3;
pub(super) const TONE: u32 = 4;
pub(super) const MIX: u32 = 5;

/// Parameter names.
pub(super) const SPRINGS_NAME: &str = "Springs";
pub(super) const TENSION_NAME: &str = "Tension";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const DRIP_NAME: &str = "Drip";
pub(super) const TONE_NAME: &str = "Tone";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const SPRINGS_RANGE: (f64, f64) = (1.0, 3.0);
pub(super) const SPRINGS_DEFAULT: f64 = 2.0;
pub(super) const TENSION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const TENSION_DEFAULT: f64 = 0.5;
pub(super) const DECAY_RANGE: (f64, f64) = (300.0, 8_000.0);
pub(super) const DECAY_DEFAULT: f64 = 2_000.0;
pub(super) const DRIP_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DRIP_DEFAULT: f64 = 0.5;
pub(super) const TONE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const TONE_DEFAULT: f64 = 0.5;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.35;

/// Most springs, for allocation.
pub(super) const MAX_SPRINGS: usize = 3;
/// Transit time of the first spring, one way and back, at zero and at
/// full tension, in ms. A tighter spring carries the wave faster.
pub(super) const TRANSIT_SLACK_MS: f64 = 55.0;
pub(super) const TRANSIT_TIGHT_MS: f64 = 22.0;
/// Length of each spring against the first, per side. No two share a
/// simple ratio, so their echoes never line up.
pub(super) const SPRING_LENGTHS: [[f64; MAX_SPRINGS]; 2] =
    [[1.0, 1.137, 1.291], [1.063, 1.211, 1.353]];
/// First-order all-pass stages per spring at `STAGE_RATE`; the count
/// scales with the rate so the chirp keeps its length in time.
pub(super) const STAGES: usize = 120;
pub(super) const STAGE_RATE: f64 = 48_000.0;
/// Most stages, for allocation (a 192 kHz session).
pub(super) const MAX_STAGES: usize = 4 * STAGES;
/// All-pass coefficient at full drip. Negative coefficients delay the
/// lows more than the highs: about 7 frames per stage near DC against
/// 0.14 near Nyquist at full drip.
pub(super) const DRIP_MAX_COEF: f64 = 0.75;
/// Tone sets the low-pass on the wet signal, from `TONE_LOW_HZ` to
/// `TONE_HIGH_HZ` on a log scale.
pub(super) const TONE_LOW_HZ: f64 = 1_200.0;
pub(super) const TONE_HIGH_HZ: f64 = 12_000.0;
pub(super) const TONE_Q: f64 = 0.707;

/// Echoes the editor's decay picture marks.
pub(super) const PICTURE_ECHOES: usize = 8;
/// Tone filter state below this is zeroed after each block.
pub(super) const FILTER_FLOOR: f32 = 1.0e-20;
/// Added to and taken from each all-pass state, so values far below
/// audibility round to zero and never go subnormal.
pub(super) const ROUND_OFF: f32 = 1.0e-18;
