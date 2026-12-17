//! Dust Deck constants.

/// Registry id.
pub const DUSTDECK_ID: &str = "openstudio.dustdeck";
/// Menu name.
pub(super) const NAME: &str = "Dust Deck";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const WEAR: u32 = 0;
pub(super) const TAPE_SPEED: u32 = 1;
pub(super) const WOW: u32 = 2;
pub(super) const WOW_RATE: u32 = 3;
pub(super) const FLUTTER: u32 = 4;
pub(super) const FLUTTER_RATE: u32 = 5;
pub(super) const WOBBLE: u32 = 6;
pub(super) const SATURATION: u32 = 7;
pub(super) const HEAD_BUMP: u32 = 8;
pub(super) const HISS: u32 = 9;
pub(super) const CRACKLE: u32 = 10;
pub(super) const DENSITY: u32 = 11;
pub(super) const DUST: u32 = 12;
pub(super) const POPS: u32 = 13;
pub(super) const RUMBLE: u32 = 14;
pub(super) const OUTPUT: u32 = 15;
pub(super) const MIX: u32 = 16;

/// Parameter names.
pub(super) const WEAR_NAME: &str = "Wear";
pub(super) const TAPE_SPEED_NAME: &str = "Tape speed";
pub(super) const WOW_NAME: &str = "Wow";
pub(super) const WOW_RATE_NAME: &str = "Wow rate";
pub(super) const FLUTTER_NAME: &str = "Flutter";
pub(super) const FLUTTER_RATE_NAME: &str = "Flutter rate";
pub(super) const WOBBLE_NAME: &str = "Stereo wobble";
pub(super) const SATURATION_NAME: &str = "Saturation";
pub(super) const HEAD_BUMP_NAME: &str = "Head bump";
pub(super) const HISS_NAME: &str = "Hiss";
pub(super) const CRACKLE_NAME: &str = "Crackle";
pub(super) const DENSITY_NAME: &str = "Crackle density";
pub(super) const DUST_NAME: &str = "Dust";
pub(super) const POPS_NAME: &str = "Pops";
pub(super) const RUMBLE_NAME: &str = "Rumble";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";

/// Tape speeds, slowest first. Slower tape rolls the highs off lower, puts
/// the head bump lower and saturates sooner.
pub(super) const TAPE_SPEED_LABELS: [&str; 4] = ["1.875 ips", "3.75 ips", "7.5 ips", "15 ips"];
/// 15 ips: open highs, so the defaults pass the input unchanged.
pub(super) const TAPE_SPEED_DEFAULT: usize = 3;
/// High roll-off corner per speed, in Hz.
pub(super) const SPEED_CUTOFF_HZ: [f64; 4] = [6_500.0, 10_000.0, 15_000.0, 20_000.0];
/// Head bump centre per speed, in Hz.
pub(super) const SPEED_BUMP_HZ: [f64; 4] = [50.0, 65.0, 80.0, 100.0];
/// Saturation drive per speed, as a multiple of the drive at 15 ips.
pub(super) const SPEED_DRIVE: [f64; 4] = [1.6, 1.3, 1.1, 1.0];

/// Ranges and defaults. Every amount rests at an exact "off".
pub(super) const AMOUNT_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const AMOUNT_DEFAULT: f64 = 0.0;
pub(super) const WOW_RATE_RANGE: (f64, f64) = (0.1, 4.0);
pub(super) const WOW_RATE_DEFAULT: f64 = 0.6;
pub(super) const FLUTTER_RATE_RANGE: (f64, f64) = (2.0, 20.0);
pub(super) const FLUTTER_RATE_DEFAULT: f64 = 8.0;
pub(super) const HEAD_BUMP_RANGE: (f64, f64) = (0.0, 6.0);
pub(super) const HEAD_BUMP_DEFAULT: f64 = 0.0;
/// Crackle clicks a second.
pub(super) const DENSITY_RANGE: (f64, f64) = (0.5, 200.0);
pub(super) const DENSITY_DEFAULT: f64 = 20.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;

/// Tape path delay every reading swings around, in milliseconds. Reported as
/// latency, and the dry signal is read at the same delay.
pub(super) const BASE_DELAY_MS: f64 = 12.0;
/// Most the wow, drift and flutter together may move the read, in ms.
pub(super) const MAX_SWING_MS: f64 = 10.0;
/// Fastest the read may move, in frames a frame, so a sudden depth change
/// glides instead of jumping in pitch.
pub(super) const DELAY_SLEW: f32 = 0.03;
/// Pitch swing of full wow and full flutter, in cents.
pub(super) const WOW_MAX_CENTS: f64 = 25.0;
pub(super) const FLUTTER_MAX_CENTS: f64 = 8.0;
/// Random drift added on top of the wow sine, as a share of its swing.
pub(super) const DRIFT_SHARE: f32 = 0.3;
/// How often the drift picks a new target, and how fast it glides there.
pub(super) const DRIFT_HOLD_SECONDS: f64 = 0.4;
pub(super) const DRIFT_GLIDE_HZ: f64 = 0.5;
/// LFO phase the right channel runs behind the left at full wobble, in
/// cycles.
pub(super) const WOBBLE_PHASE: f32 = 0.25;

/// Saturation drive at full amount, its asymmetry bias.
pub(super) const SATURATION_DRIVE: f64 = 3.5;
pub(super) const SATURATION_BIAS: f32 = 0.1;
/// Head bump resonance.
pub(super) const HEAD_BUMP_Q: f64 = 0.9;
/// Q of the high roll-off, and where it reads as open.
pub(super) const ROLLOFF_Q: f64 = 0.6;
pub(super) const ROLLOFF_OPEN: f64 = 19_900.0;

/// Hiss: level at full amount and the low-pass that softens it.
pub(super) const HISS_MAX_DB: f32 = -30.0;
pub(super) const HISS_TONE_HZ: f64 = 8_000.0;
/// Crackle: click level at full amount, quietest click as a share of the
/// loudest, and the band the clicks ring in.
pub(super) const CRACKLE_LEVEL: f32 = 1.2;
pub(super) const CRACKLE_FLOOR: f32 = 0.15;
pub(super) const CRACKLE_HZ: f64 = 3_200.0;
pub(super) const CRACKLE_Q: f64 = 1.4;
/// Dust: fine ticks a second and tick level at full amount, and their band.
pub(super) const DUST_RATE: f64 = 400.0;
pub(super) const DUST_LEVEL: f32 = 0.25;
pub(super) const DUST_HZ: f64 = 7_500.0;
pub(super) const DUST_Q: f64 = 0.9;
/// Pops: thumps a second and level at full amount, and their band.
pub(super) const POP_RATE: f64 = 1.5;
pub(super) const POP_LEVEL: f32 = 3.0;
pub(super) const POP_FLOOR: f32 = 0.4;
pub(super) const POP_HZ: f64 = 220.0;
pub(super) const POP_Q: f64 = 0.7;
/// Rumble: level at full amount, its low-pass, and the slow swell of a
/// turntable at 33 1/3 rpm.
pub(super) const RUMBLE_LEVEL: f32 = 1.5;
pub(super) const RUMBLE_HZ: f64 = 32.0;
pub(super) const RUMBLE_Q: f64 = 0.7;
pub(super) const RUMBLE_SWELL_HZ: f64 = 0.555;
pub(super) const RUMBLE_SWELL: f32 = 0.5;

/// Wear: what full Wear adds to each amount, the head bump it adds and the
/// roll-off it ends at.
pub(super) const WEAR_WOW: f64 = 0.4;
pub(super) const WEAR_FLUTTER: f64 = 0.4;
pub(super) const WEAR_SATURATION: f64 = 0.4;
pub(super) const WEAR_HISS: f64 = 0.4;
pub(super) const WEAR_CRACKLE: f64 = 0.3;
pub(super) const WEAR_DUST: f64 = 0.4;
pub(super) const WEAR_POPS: f64 = 0.2;
pub(super) const WEAR_RUMBLE: f64 = 0.2;
pub(super) const WEAR_HEAD_BUMP_DB: f64 = 2.0;
pub(super) const WEAR_CUTOFF_HZ: f64 = 4_000.0;
/// Glide of the Wear macro, in seconds, so a jump sweeps the roll-off
/// without a click.
pub(super) const WEAR_GLIDE_SECONDS: f64 = 0.05;

/// Filter state below this is zeroed once per control block, so it never
/// goes denormal.
pub(super) const DENORMAL_FLOOR: f64 = 1.0e-20;

/// Seed of the drift and every noise layer.
pub(super) const NOISE_SEED: u32 = 0x0d05_7dec;
