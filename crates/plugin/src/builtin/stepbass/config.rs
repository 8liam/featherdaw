//! Step Bass constants.

pub const STEPBASS_ID: &str = "openstudio.stepbass";
pub(super) const NAME: &str = "Step Bass";

pub(super) const WAVE_LABELS: [&str; 2] = ["Saw", "Square"];
pub(super) const RATE_LABELS: [&str; 4] = ["1/8", "1/16", "1/16T", "1/32"];
/// Beats per step for each entry of `RATE_LABELS`.
pub(super) const RATE_BEATS: [f64; 4] = [0.5, 0.25, 1.0 / 6.0, 0.125];
pub(super) const STEPS: usize = 16;
/// Tempo used while the transport reports none.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Keys remembered for legato and transposition.
pub(super) const HELD_KEYS: usize = 16;
/// Played notes at or above this velocity are accented.
pub(super) const ACCENT_VELOCITY: f32 = 0.8;
/// Filter envelope sweep at full Env Mod, in semitones.
pub(super) const ENV_RANGE: f64 = 60.0;
/// Extra sweep and level of a fully accented note.
pub(super) const ACCENT_SWEEP: f64 = 24.0;
pub(super) const ACCENT_LEVEL: f64 = 0.8;
/// Accented notes decay this much faster.
pub(super) const ACCENT_DECAY: f64 = 0.5;
/// Resonance 0 to 1 maps to ladder feedback 0 to this.
pub(super) const MAX_FEEDBACK: f64 = 3.9;
/// Highest cutoff as a fraction of the sample rate.
pub(super) const MAX_CUTOFF: f64 = 0.42;
/// Lowest cutoff in hertz.
pub(super) const MIN_CUTOFF: f64 = 20.0;
/// Drive 0 to 1 maps to input gain 1 to 1 + this.
pub(super) const DRIVE_RANGE: f64 = 6.0;
/// Amp attack and release in milliseconds, short to keep notes punchy.
pub(super) const AMP_ATTACK_MS: f64 = 2.0;
pub(super) const AMP_RELEASE_MS: f64 = 12.0;
/// Below this, filter state is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;
/// Output gain after the ladder, which loses level as resonance rises.
pub(super) const OUTPUT_GAIN: f64 = 0.9;
/// Gate lengths at or above this tie into the next step.
pub(super) const FULL_GATE: f64 = 0.999;
/// Step positions within this many steps below a boundary count as on it,
/// so rounding in the song position never delays a step by a frame.
pub(super) const GRID_EPSILON: f64 = 1e-6;
