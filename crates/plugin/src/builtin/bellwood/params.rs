//! Bellwood parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::MODEL_LABELS;
use crate::ParamUnit::{Hertz, Milliseconds, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps, Toggle};

pub(super) const MODEL: usize = 0;
pub(super) const HARDNESS: usize = 1;
pub(super) const MALLET_NOISE: usize = 2;
pub(super) const POSITION: usize = 3;
pub(super) const DECAY: usize = 4;
pub(super) const DAMPING: usize = 5;
pub(super) const STRETCH: usize = 6;
pub(super) const RESONATOR: usize = 7;
pub(super) const VELOCITY: usize = 8;
pub(super) const VELOCITY_HARDNESS: usize = 9;
pub(super) const RELEASE: usize = 10;
pub(super) const SUSTAIN: usize = 11;
pub(super) const MOTOR: usize = 12;
pub(super) const MOTOR_RATE: usize = 13;
pub(super) const SPREAD: usize = 14;
pub(super) const TONE: usize = 15;
pub(super) const TUNE: usize = 16;
pub(super) const FINE: usize = 17;
pub(super) const LEVEL: usize = 18;

pub(super) const PARAM_COUNT: usize = 19;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Model", 0.0, 5.0, 0.0, Choice(&MODEL_LABELS)),
    Param("Hardness", 0.0, 1.0, 0.45, Linear(Percent)),
    Param("Mallet Noise", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("Position", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Decay", 100.0, 20_000.0, 2_500.0, Log(Milliseconds)),
    Param("Damping", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Stretch", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Resonator", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Velocity", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Velocity Hardness", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Release", 10.0, 5_000.0, 250.0, Log(Milliseconds)),
    Param("Sustain", 0.0, 1.0, 0.0, Toggle),
    Param("Motor", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Motor Rate", 0.5, 12.0, 5.0, Log(Hertz)),
    Param("Spread", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Tone", 500.0, 20_000.0, 14_000.0, Log(Hertz)),
    Param("Tune", -24.0, 24.0, 0.0, Steps(Semitones)),
    Param("Fine", -1.0, 1.0, 0.0, Linear(Semitones)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];
