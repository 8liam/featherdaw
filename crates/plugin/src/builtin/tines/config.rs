//! Tines constants.

pub const TINES_ID: &str = "openstudio.tines";
pub(super) const NAME: &str = "Tines";

/// Voices that can ring at once.
pub(super) const POLYPHONY: usize = 16;
pub(super) const TREMOLO_LABELS: [&str; 2] = ["Tremolo", "Autopan"];
/// Tremolo Mode value that pans instead of pulsing both sides together.
pub(super) const AUTOPAN: f64 = 1.0;

/// The tonebar rings this much longer than the tine.
pub(super) const BAR_DECAY_RATIO: f64 = 1.6;
/// The tonebar picks up the tine's energy over about this long.
pub(super) const BAR_RISE_MS: f64 = 7.0;
/// The tonebar sits this far sharp of the tine, for a slow beat.
pub(super) const BAR_DETUNE_CENTS: f64 = 0.7;
/// The bell partial: the tine's second bending mode, near the seventh
/// harmonic and a touch flat of it.
pub(super) const BELL_RATIO: f64 = 6.9;
/// Decays halve every this many keys above middle C and double below it.
pub(super) const DECAY_HALVING_KEYS: f64 = 20.0;
pub(super) const MIDDLE_C: f64 = 60.0;
/// Pickup drive at full Bark and full velocity, on top of 1.
pub(super) const BARK_GAIN: f64 = 6.0;
/// Velocity is raised to this power before it drives the pickup.
pub(super) const BARK_CURVE: f64 = 2.0;
/// Pickup offset from the tine's centre at full Pickup, in drive units.
pub(super) const PICKUP_BIAS: f64 = 1.1;
/// Velocity is raised to this power for the level.
pub(super) const VELOCITY_CURVE: f64 = 1.6;
/// Hammer strike: noise level at full Hammer and velocity, its decay, and
/// the low-pass over it at full Hammer and at none.
pub(super) const HAMMER_LEVEL: f64 = 0.35;
pub(super) const HAMMER_MS: f64 = 5.0;
pub(super) const HAMMER_HZ: (f64, f64) = (900.0, 5_000.0);
/// Damper on note off: noise level at full Release Noise, its decay and
/// low-pass.
pub(super) const DAMPER_LEVEL: f64 = 0.4;
pub(super) const DAMPER_MS: f64 = 140.0;
pub(super) const DAMPER_HZ: f64 = 700.0;
/// Shortest attack, so a hard note start does not click.
pub(super) const ATTACK_MS: f64 = 0.4;
/// The highest partial frequency as a fraction of the sample rate, and the
/// width of the fade below it.
pub(super) const PARTIAL_LIMIT: f64 = 0.45;
pub(super) const PARTIAL_FADE: f64 = 0.05;
/// A voice ends below this level.
pub(super) const SILENT: f64 = 1e-5;
/// Filter state below this is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;
/// DC blocker cutoff.
pub(super) const DC_HZ: f64 = 12.0;
/// Drive at which the preamp is fully saturated; below it the clean
/// signal is blended in, so 0 dB is clean.
pub(super) const MAX_DRIVE_DB: f64 = 24.0;
/// Highest Tone cutoff as a fraction of the sample rate.
pub(super) const MAX_TONE: f64 = 0.45;
/// Chorus: centre delay and swing either side, in milliseconds, and how far
/// the right side's sweep runs behind the left, in cycles.
pub(super) const CHORUS_DELAY_MS: f64 = 7.0;
pub(super) const CHORUS_SWING_MS: f64 = 2.5;
pub(super) const CHORUS_SPREAD: f64 = 0.25;
/// Points in each editor curve.
pub(super) const CURVE_POINTS: usize = 160;
/// Tremolo cycles the editor curve shows.
pub(super) const CURVE_CYCLES: f64 = 2.0;
/// Frames of voice sum mixed at a time.
pub(super) const MIX_FRAMES: usize = 64;
