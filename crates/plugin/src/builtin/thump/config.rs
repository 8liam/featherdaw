//! Thump constants.

pub const THUMP_ID: &str = "openstudio.thump";
pub(super) const NAME: &str = "Thump";

pub(super) const GLIDE_LABELS: [&str; 2] = ["Legato", "Always"];
/// Glide Mode value that glides into every note, not only overlapping ones.
pub(super) const GLIDE_ALWAYS: f64 = 1.0;
/// Keys remembered for last-note priority.
pub(super) const HELD_KEYS: usize = 16;
/// Body 0 to 1 maps to an attack of `MIN_ATTACK_MS` to this.
pub(super) const MAX_ATTACK_MS: f64 = 80.0;
/// Shortest attack, so a hard note start does not click.
pub(super) const MIN_ATTACK_MS: f64 = 0.5;
/// The amp envelope ends below this level.
pub(super) const SILENT: f64 = 1e-5;
/// Below this level a retrigger restarts the oscillator at phase zero.
pub(super) const PHASE_RESET_LEVEL: f64 = 1e-3;
/// Filter state below this is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;
/// Kick layer tone: sweep in semitones, sweep and decay times in
/// milliseconds, and distortion.
pub(super) const KICK_SWEEP: f64 = 28.0;
pub(super) const KICK_SWEEP_MS: f64 = 30.0;
pub(super) const KICK_DECAY_MS: f64 = 260.0;
pub(super) const KICK_DISTORTION: f64 = 0.15;
/// Highest Tone cutoff as a fraction of the sample rate.
pub(super) const MAX_TONE: f64 = 0.45;
