use super::super::instrument::{PITCH_ENV_SPECS, Param, Scale};
use crate::ParamUnit::{Hertz, Milliseconds, None, Percent, Semitones};
use Scale::{Choice, Linear, Log, Steps};

const WAVES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Noise"];
pub(super) const AMP: std::ops::Range<usize> = 18..22;
pub(super) const FILTER_ENV: std::ops::Range<usize> = 27..31;
pub(super) const MODE: usize = 35;
/// Amount, decay and curve of the pitch envelope, appended after the
/// original parameters.
pub(super) const PITCH_ENV: std::ops::Range<usize> = 38..41;

pub(super) const SPECS: [Param; 41] = [
    Param("Osc 1 Wave", 0.0, 4.0, 2.0, Choice(WAVES)),
    Param("Osc 1 Coarse", -48.0, 48.0, 0.0, Steps(Semitones)),
    Param("Osc 1 Fine (cents)", -100.0, 100.0, 0.0, Linear(None)),
    Param("Osc 1 Level", 0.0, 1.0, 0.72, Linear(Percent)),
    Param("Osc 1 Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Osc 1 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Osc 2 Wave", 0.0, 4.0, 1.0, Choice(WAVES)),
    Param("Osc 2 Coarse", -48.0, 48.0, -12.0, Steps(Semitones)),
    Param("Osc 2 Fine (cents)", -100.0, 100.0, 0.0, Linear(None)),
    Param("Osc 2 Level", 0.0, 1.0, 0.24, Linear(Percent)),
    Param("Osc 2 Pan", -1.0, 1.0, -0.12, Linear(Percent)),
    Param("Osc 2 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Osc 3 Wave", 0.0, 4.0, 0.0, Choice(WAVES)),
    Param("Osc 3 Coarse", -48.0, 48.0, 0.0, Steps(Semitones)),
    Param("Osc 3 Fine (cents)", -100.0, 100.0, 4.0, Linear(None)),
    Param("Osc 3 Level", 0.0, 1.0, 0.13, Linear(Percent)),
    Param("Osc 3 Pan", -1.0, 1.0, 0.12, Linear(Percent)),
    Param("Osc 3 Phase", 0.0, 1.0, 0.25, Linear(Percent)),
    Param("Amp Attack", 0.5, 5_000.0, 8.0, Log(Milliseconds)),
    Param("Amp Decay", 1.0, 5_000.0, 320.0, Log(Milliseconds)),
    Param("Amp Sustain", 0.0, 1.0, 0.69, Linear(Percent)),
    Param("Amp Release", 1.0, 10_000.0, 210.0, Log(Milliseconds)),
    Param(
        "Filter Type",
        0.0,
        2.0,
        0.0,
        Choice(&["Low Pass", "High Pass", "Band Pass"]),
    ),
    Param("Cutoff", 20.0, 20_000.0, 2_700.0, Log(Hertz)),
    Param("Resonance", 0.0, 1.0, 0.22, Linear(Percent)),
    Param(
        "Filter Envelope Amount",
        -72.0,
        72.0,
        13.0,
        Linear(Semitones),
    ),
    Param("Filter Key Tracking", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Filter Attack", 0.5, 5_000.0, 12.0, Log(Milliseconds)),
    Param("Filter Decay", 1.0, 5_000.0, 320.0, Log(Milliseconds)),
    Param("Filter Sustain", 0.0, 1.0, 0.28, Linear(Percent)),
    Param("Filter Release", 1.0, 10_000.0, 240.0, Log(Milliseconds)),
    Param("Unison Voices", 1.0, 7.0, 1.0, Steps(None)),
    Param("Unison Spread (cents)", 0.0, 100.0, 21.0, Linear(None)),
    Param("Unison Stereo Width", 0.0, 1.0, 0.65, Linear(Percent)),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param(
        "Voice Mode",
        0.0,
        2.0,
        0.0,
        Choice(&["Poly", "Mono", "Legato"]),
    ),
    Param("Velocity Sensitivity", 0.0, 1.0, 0.72, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.66, Linear(Percent)),
    PITCH_ENV_SPECS[0],
    PITCH_ENV_SPECS[1],
    PITCH_ENV_SPECS[2],
];
