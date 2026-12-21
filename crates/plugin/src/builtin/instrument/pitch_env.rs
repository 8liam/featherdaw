//! A one-shot pitch envelope shared by the synths: each note starts
//! `amount` semitones away and returns to its key over the decay time. A
//! short, large sweep gives the "zap" of a digital pluck.

use super::params::{Param, Scale};
use crate::ParamUnit::{Milliseconds, Percent, Semitones};

/// Sweep range in semitones either way.
pub(in crate::builtin) const PITCH_ENV_RANGE: f64 = 48.0;
/// Decay range in milliseconds, and the default.
pub(in crate::builtin) const PITCH_ENV_DECAY_MS: (f64, f64, f64) = (1.0, 2_000.0, 40.0);
/// Default curve: a fast drop that eases into the note.
pub(in crate::builtin) const PITCH_ENV_CURVE: f64 = 0.5;
/// The curve's exponent spans 2^0 (a straight line) to 2^this.
const CURVE_OCTAVES: f64 = 3.0;
const MS_PER_SECOND: f64 = 1_000.0;

/// The three parameters, in saved order: amount, decay and curve.
pub(in crate::builtin) const PITCH_ENV_SPECS: [Param; 3] = [
    Param(
        "Pitch Env Amount",
        -PITCH_ENV_RANGE,
        PITCH_ENV_RANGE,
        0.0,
        Scale::Linear(Semitones),
    ),
    Param(
        "Pitch Env Decay",
        PITCH_ENV_DECAY_MS.0,
        PITCH_ENV_DECAY_MS.1,
        PITCH_ENV_DECAY_MS.2,
        Scale::Log(Milliseconds),
    ),
    Param(
        "Pitch Env Curve",
        0.0,
        1.0,
        PITCH_ENV_CURVE,
        Scale::Linear(Percent),
    ),
];

/// A pitch envelope's settings, read once per block.
#[derive(Clone, Copy, Default)]
pub(in crate::builtin) struct PitchEnv {
    amount: f64,
    /// Frames from the note start to the end of the sweep.
    frames: f64,
    /// Exponent of the fall: 1 is a straight line, higher drops faster.
    power: f64,
}

impl PitchEnv {
    /// From the amount in semitones, the decay in milliseconds and the curve
    /// from 0 (straight) to 1 (steepest).
    pub(in crate::builtin) fn new([amount, decay, curve]: [f64; 3], rate: f64) -> Self {
        Self {
            amount,
            frames: (decay / MS_PER_SECOND * rate).max(1.0),
            power: (curve.clamp(0.0, 1.0) * CURVE_OCTAVES).exp2(),
        }
    }

    /// Whether the envelope moves the pitch at all.
    pub(in crate::builtin) fn on(&self) -> bool {
        self.amount != 0.0
    }

    /// Whether a note `clock` frames old is still sweeping.
    pub(in crate::builtin) fn sweeping(&self, clock: f64) -> bool {
        self.on() && clock < self.frames
    }

    /// The pitch offset in semitones of a note `clock` frames old.
    pub(in crate::builtin) fn semitones(&self, clock: f64) -> f64 {
        if !self.sweeping(clock) {
            return 0.0;
        }
        self.amount * (1.0 - clock / self.frames).powf(self.power)
    }
}

/// Share of the picture past the end of the sweep, so its landing shows.
const PICTURE_TAIL: f64 = 1.25;
/// Points across a pitch envelope picture.
const PICTURE_POINTS: usize = 64;

/// The pitch envelope `[amount, decay, curve]` as a picture around a centre
/// line: up for a sweep from above, down for one from below, over a little
/// more than the decay time.
pub(in crate::builtin) fn pitch_env_curve(settings: [f64; 3]) -> crate::layout::CurvePoints {
    // At 1000 frames a second, frames are milliseconds.
    let env = PitchEnv::new(settings, MS_PER_SECOND);
    let span = env.frames * PICTURE_TAIL;
    (0..=PICTURE_POINTS)
        .map(|step| {
            let x = step as f64 / PICTURE_POINTS as f64;
            let share = env.semitones(x * span) / PITCH_ENV_RANGE;
            [x as f32, (0.5 + 0.5 * share.clamp(-1.0, 1.0)) as f32]
        })
        .collect()
}
