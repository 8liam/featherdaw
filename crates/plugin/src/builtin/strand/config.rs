//! Strand constants.

pub const STRAND_ID: &str = "openstudio.strand";
pub(super) const NAME: &str = "Strand";

pub(super) const MODE_LABELS: [&str; 2] = ["Pluck", "Bow"];
pub(super) const MODE_BOW: usize = 1;

/// Voices allocated up front.
pub(super) const VOICES: usize = 16;
/// The lowest string frequency the delay lines are sized for.
pub(super) const LOWEST_HZ: f64 = 16.0;
/// Extra delay-line frames beyond the longest period.
pub(super) const DELAY_PAD: usize = 8;
/// The fractional part of the delay is kept above this, so the allpass
/// interpolator stays well behaved.
pub(super) const MIN_FRACTION: f64 = 0.1;
/// The loop filter's two-tap blend at full damping.
pub(super) const MAX_BLEND: f64 = 0.5;
/// A voice whose level follower falls below this goes idle.
pub(super) const SILENCE: f64 = 1e-5;
/// Per-sample fall of the level follower.
pub(super) const FOLLOWER_FALL: f64 = 0.9995;
/// Peak pluck excitation.
pub(super) const PLUCK_LEVEL: f64 = 0.9;
/// Pick hardness 0 to 1 maps to an excitation lowpass coefficient from this
/// (dull) to 0 (bright).
pub(super) const SOFT_PICK: f64 = 0.85;
/// Bow velocity range, in the model's units.
pub(super) const BOW_MIN_VELOCITY: f64 = 0.05;
pub(super) const BOW_VELOCITY_RANGE: f64 = 0.25;
/// Bow output gain, so a bowed note sits near a plucked one.
pub(super) const BOW_GAIN: f64 = 2.5;
/// Body resonances in hertz at the middle body size, and their gains.
pub(super) const BODY_MODES: [(f64, f64); 3] = [(190.0, 1.0), (440.0, 0.7), (1_150.0, 0.45)];
/// Body size 0 to 1 scales the resonances over this many octaves.
pub(super) const BODY_OCTAVES: f64 = 2.0;
/// State-variable damping of the body resonances.
pub(super) const BODY_DAMPING: f64 = 0.25;
/// Body output gain.
pub(super) const BODY_GAIN: f64 = 0.2;
/// Below this, delay-line samples are flushed to zero.
pub(super) const FLUSH: f64 = 1e-18;
