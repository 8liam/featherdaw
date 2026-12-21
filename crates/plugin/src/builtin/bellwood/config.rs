//! Bellwood constants.

pub const BELLWOOD_ID: &str = "openstudio.bellwood";
pub(super) const NAME: &str = "Bellwood";

/// Voices that can ring at once.
pub(super) const POLYPHONY: usize = 24;
/// Modes each struck body rings with.
pub(super) const MODES: usize = 8;

pub(super) const MODEL_LABELS: [&str; 6] =
    ["Wood Bar", "Metal Bar", "Free Bar", "Bell", "Tine", "Glass"];

/// One struck body: each mode's frequency as a ratio of the note, its
/// level, and its ring time as a share of the fundamental's.
pub(super) struct Model {
    pub ratios: [f64; MODES],
    pub gains: [f64; MODES],
    pub decays: [f64; MODES],
    /// The fundamental's ring time against the Decay setting.
    pub decay_scale: f64,
}

/// Models in `MODEL_LABELS` order. The wood and metal bars are tuned bars
/// with their second and third modes cut near the fourth and tenth
/// harmonics; the free bar is an untuned free-free beam; the bell is
/// pitched at its nominal with the hum two octaves and the prime one
/// octave down; the tine is a clamped-free beam with a little second and
/// third harmonic from its clamp; the glass is a thin bowl.
pub(super) const MODELS: [Model; 6] = [
    Model {
        ratios: [1.0, 3.99, 9.14, 15.2, 21.8, 29.5, 37.6, 46.5],
        gains: [1.0, 0.55, 0.3, 0.16, 0.1, 0.06, 0.04, 0.03],
        decays: [1.0, 0.3, 0.14, 0.08, 0.05, 0.035, 0.025, 0.02],
        decay_scale: 0.4,
    },
    Model {
        ratios: [1.0, 4.0, 10.0, 17.6, 27.0, 38.4, 51.2, 65.0],
        gains: [1.0, 0.45, 0.25, 0.12, 0.08, 0.05, 0.03, 0.02],
        decays: [1.0, 0.5, 0.3, 0.2, 0.14, 0.1, 0.08, 0.06],
        decay_scale: 1.6,
    },
    Model {
        ratios: [1.0, 2.756, 5.404, 8.933, 13.344, 18.64, 24.81, 31.87],
        gains: [1.0, 0.5, 0.3, 0.2, 0.13, 0.08, 0.05, 0.03],
        decays: [1.0, 0.7, 0.5, 0.38, 0.3, 0.24, 0.2, 0.16],
        decay_scale: 1.0,
    },
    Model {
        ratios: [1.0, 0.5, 0.6, 0.75, 0.25, 1.33, 1.68, 2.0],
        gains: [1.0, 0.6, 0.55, 0.35, 0.3, 0.3, 0.2, 0.15],
        decays: [1.0, 1.4, 0.8, 0.6, 2.0, 0.45, 0.35, 0.3],
        decay_scale: 2.0,
    },
    Model {
        ratios: [1.0, 2.0, 3.0, 6.267, 17.55, 34.39, 56.84, 84.9],
        gains: [1.0, 0.08, 0.03, 0.4, 0.2, 0.08, 0.04, 0.02],
        decays: [1.0, 0.8, 0.6, 0.25, 0.1, 0.05, 0.03, 0.02],
        decay_scale: 0.8,
    },
    Model {
        ratios: [1.0, 2.32, 4.25, 6.63, 9.38, 12.5, 16.0, 19.8],
        gains: [1.0, 0.45, 0.3, 0.2, 0.12, 0.08, 0.05, 0.03],
        decays: [1.0, 0.85, 0.7, 0.55, 0.45, 0.38, 0.3, 0.25],
        decay_scale: 1.5,
    },
];

/// Mallet contact time at Hardness 0 and 1, in milliseconds. A shorter
/// contact reaches higher modes.
pub(super) const CONTACT_MS: (f64, f64) = (6.0, 0.25);
/// Mallet noise: level at full Mallet Noise, and its low-pass at Hardness
/// 0 and 1.
pub(super) const NOISE_LEVEL: f64 = 0.25;
pub(super) const NOISE_HZ: (f64, f64) = (1_500.0, 9_000.0);
/// How far Position 1 moves the strike from the centre, as a share of the
/// bar's length.
pub(super) const POSITION_SPAN: f64 = 0.42;
/// A mode above the limit still counts this much towards whether the voice
/// is sounding, so its ring ends before the voice is reused.
pub(super) const FOLDED_WEIGHT: f64 = 0.01;
/// Velocity is raised to this power for the level.
pub(super) const VELOCITY_CURVE: f64 = 1.5;
/// How far Stretch bends the upper modes: ratio^(1 + Stretch * this).
pub(super) const STRETCH_DEPTH: f64 = 0.06;
/// Extra damping at full Damping, per unit of mode ratio above 1.
pub(super) const DAMPING_DEPTH: f64 = 1.5;
/// Ring times halve every this many keys above middle C.
pub(super) const DECAY_HALVING_KEYS: f64 = 24.0;
pub(super) const MIDDLE_C: f64 = 60.0;
/// The tube under the bar: rings this much longer than the fundamental,
/// this far sharp of it, and fills over about this long.
pub(super) const TUBE_DECAY_RATIO: f64 = 1.5;
pub(super) const TUBE_DETUNE_CENTS: f64 = 1.5;
pub(super) const TUBE_RISE_MS: f64 = 25.0;
/// The tube's level at full Resonator.
pub(super) const TUBE_LEVEL: f64 = 0.7;
/// Keys either side of middle C that reach a full pan at full Spread.
pub(super) const PAN_KEYS: f64 = 36.0;
/// The motor's right side runs this far behind the left, in cycles, at
/// full Spread.
pub(super) const MOTOR_SPREAD: f64 = 0.25;
/// The highest mode frequency as a fraction of the sample rate, and the
/// width of the fade below it.
pub(super) const MODE_LIMIT: f64 = 0.45;
pub(super) const MODE_FADE: f64 = 0.05;
/// Highest Tone cutoff as a fraction of the sample rate.
pub(super) const MAX_TONE: f64 = 0.45;
/// A voice ends below this level.
pub(super) const SILENT: f64 = 1e-5;
/// Filter state below this is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;
/// Overall level so a hard chord sits under full scale.
pub(super) const OUTPUT_GAIN: f64 = 0.5;
/// Points in each editor curve.
pub(super) const CURVE_POINTS: usize = 160;
/// The longest ring the decay curve shows, in milliseconds.
pub(super) const CURVE_SPAN_MS: f64 = 8_000.0;
/// The mode picture spans this many octaves above the lowest mode.
pub(super) const CURVE_OCTAVES: f64 = 7.0;
/// Frames of voice sum mixed at a time.
pub(super) const MIX_FRAMES: usize = 64;
