//! Undertow constants.

/// Registry id.
pub const UNDERTOW_ID: &str = "openstudio.undertow";
/// Menu name.
pub(super) const NAME: &str = "Undertow";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const AGE: u32 = 0;
pub(super) const SUBMERGE: u32 = 1;
pub(super) const WOW: u32 = 2;
pub(super) const WOW_RATE: u32 = 3;
pub(super) const FLUTTER: u32 = 4;
pub(super) const FLUTTER_RATE: u32 = 5;
pub(super) const SATURATION: u32 = 6;
pub(super) const HEAD_BUMP: u32 = 7;
pub(super) const HISS: u32 = 8;
pub(super) const CRACKLE: u32 = 9;
pub(super) const TONE: u32 = 10;
pub(super) const BITS: u32 = 11;
pub(super) const RATE: u32 = 12;
pub(super) const OUTPUT: u32 = 13;
pub(super) const MIX: u32 = 14;

/// Parameter names.
pub(super) const AGE_NAME: &str = "Age";
pub(super) const SUBMERGE_NAME: &str = "Submerge";
pub(super) const WOW_NAME: &str = "Wow";
pub(super) const WOW_RATE_NAME: &str = "Wow rate";
pub(super) const FLUTTER_NAME: &str = "Flutter";
pub(super) const FLUTTER_RATE_NAME: &str = "Flutter rate";
pub(super) const SATURATION_NAME: &str = "Saturation";
pub(super) const HEAD_BUMP_NAME: &str = "Head bump";
pub(super) const HISS_NAME: &str = "Hiss";
pub(super) const CRACKLE_NAME: &str = "Crackle";
pub(super) const TONE_NAME: &str = "Tone";
pub(super) const BITS_NAME: &str = "Bits";
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults. Every amount rests at an exact "off".
pub(super) const AMOUNT_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const AMOUNT_DEFAULT: f64 = 0.0;
pub(super) const WOW_RATE_RANGE: (f64, f64) = (0.25, 2.0);
pub(super) const WOW_RATE_DEFAULT: f64 = 0.5;
pub(super) const FLUTTER_RATE_RANGE: (f64, f64) = (4.0, 12.0);
pub(super) const FLUTTER_RATE_DEFAULT: f64 = 7.0;
pub(super) const HEAD_BUMP_RANGE: (f64, f64) = (0.0, 6.0);
pub(super) const HEAD_BUMP_DEFAULT: f64 = 0.0;
pub(super) const TONE_RANGE: (f64, f64) = (300.0, 20_000.0);
pub(super) const TONE_DEFAULT: f64 = 20_000.0;
pub(super) const BITS_RANGE: (f64, f64) = (4.0, 24.0);
pub(super) const BITS_DEFAULT: f64 = 24.0;
pub(super) const RATE_RANGE: (f64, f64) = (1_000.0, 96_000.0);
pub(super) const RATE_DEFAULT: f64 = 96_000.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// Tape path delay every reading swings around, in milliseconds. Reported as
/// latency, and the dry signal is read at the same delay.
pub(super) const BASE_DELAY_MS: f64 = 14.0;
/// Most the wow, drift and flutter together may move the read, in ms.
pub(super) const MAX_SWING_MS: f64 = 12.0;
/// Fastest the read may move, in frames a frame (about 50 cents). Normal
/// wow and flutter stay under it; a sudden depth change glides instead of
/// jumping in pitch.
pub(super) const DELAY_SLEW: f32 = 0.03;
/// Pitch swing of full wow and full flutter, in cents.
pub(super) const WOW_MAX_CENTS: f64 = 20.0;
pub(super) const FLUTTER_MAX_CENTS: f64 = 6.0;
/// Random drift added on top of the wow sine, as a share of its swing.
pub(super) const DRIFT_SHARE: f32 = 0.35;
/// How often the drift picks a new target, and how fast it glides there.
pub(super) const DRIFT_HOLD_SECONDS: f64 = 0.3;
pub(super) const DRIFT_GLIDE_HZ: f64 = 0.6;
/// Saturation: drive at full amount, the asymmetry bias and its shape.
pub(super) const SATURATION_DRIVE: f64 = 3.0;
pub(super) const SATURATION_BIAS: f32 = 0.15;
/// Head bump peak.
pub(super) const HEAD_BUMP_HZ: f64 = 90.0;
pub(super) const HEAD_BUMP_Q: f64 = 0.8;
/// Hiss: level at full amount and the low-pass that softens it.
pub(super) const HISS_MAX_DB: f32 = -24.0;
pub(super) const HISS_TONE_HZ: f64 = 7_000.0;
/// Crackle: clicks a second and click level at full amount, and the band
/// the clicks ring in.
pub(super) const CRACKLE_MAX_RATE: f64 = 40.0;
pub(super) const CRACKLE_LEVEL: f32 = 1.5;
/// Quietest click as a share of the loudest.
pub(super) const CRACKLE_FLOOR: f32 = 0.2;
pub(super) const CRACKLE_HZ: f64 = 2_500.0;
pub(super) const CRACKLE_Q: f64 = 1.2;
/// Low-pass: reads as open from here and its resonance at rest.
pub(super) const LOW_PASS_OPEN: f64 = 19_900.0;
pub(super) const LOW_PASS_Q: f64 = 0.707;
/// Output of the state-variable filter that is the low-pass.
pub(super) const LOW_PASS_MODE: usize = 0;
/// Filter state below this is zeroed, so it never goes denormal.
pub(super) const DENORMAL_FLOOR: f64 = 1.0e-20;
/// Bits at which quantizing is off.
pub(super) const BITS_OFF: f64 = 24.0;

/// Age: what full Age adds to each amount, and the low-pass it ends at.
pub(super) const AGE_WOW: f64 = 0.5;
pub(super) const AGE_FLUTTER: f64 = 0.4;
pub(super) const AGE_SATURATION: f64 = 0.5;
pub(super) const AGE_HEAD_BUMP_DB: f64 = 3.0;
pub(super) const AGE_HISS: f64 = 0.35;
pub(super) const AGE_CRACKLE: f64 = 0.3;
pub(super) const AGE_CUTOFF_HZ: f64 = 6_000.0;

/// Submerge: the low-pass it ends at, the resonance and wobble it adds, the
/// smear blend and the gain that makes up for the lost highs.
pub(super) const SUBMERGE_CUTOFF_HZ: f64 = 300.0;
pub(super) const SUBMERGE_Q: f64 = 0.25;
pub(super) const SUBMERGE_CENTS: f64 = 12.0;
pub(super) const SUBMERGE_SMEAR: f32 = 0.6;
pub(super) const SUBMERGE_GAIN_DB: f32 = 4.0;

/// Smear all-passes per channel: lengths in ms, the right channel's
/// stretch, and the all-pass gain.
pub(super) const SMEAR_MS: [f64; 4] = [11.3, 17.9, 26.1, 37.7];
pub(super) const SMEAR_STEREO: f64 = 1.07;
pub(super) const SMEAR_GAIN: f32 = 0.6;

/// Glide of the Age and Submerge macros, in seconds. Longer than other
/// parameters so a jump sweeps the low-pass without a click.
pub(super) const MACRO_GLIDE_SECONDS: f64 = 0.05;

/// Seed of the drift, hiss and crackle noise.
pub(super) const NOISE_SEED: u32 = 0x0dd_7a9e;
/// Open end of the frequency sweeps, where Age and Submerge start.
pub(super) const OPEN_HZ: f64 = 20_000.0;
