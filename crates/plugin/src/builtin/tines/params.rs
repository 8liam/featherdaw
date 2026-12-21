//! Tines parameter list. The index of an entry is its saved id: append only,
//! never reorder.

use super::config::TREMOLO_LABELS;
use crate::ParamUnit::{Decibels, Hertz, Milliseconds, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps};

pub(super) const TUNE: usize = 0;
pub(super) const TINE: usize = 1;
pub(super) const BARK: usize = 2;
pub(super) const PICKUP: usize = 3;
pub(super) const BELL: usize = 4;
pub(super) const BELL_DECAY: usize = 5;
pub(super) const HAMMER: usize = 6;
pub(super) const VELOCITY: usize = 7;
pub(super) const DECAY: usize = 8;
pub(super) const RELEASE: usize = 9;
pub(super) const RELEASE_NOISE: usize = 10;
pub(super) const DRIVE: usize = 11;
pub(super) const TONE: usize = 12;
pub(super) const TREMOLO: usize = 13;
pub(super) const TREMOLO_RATE: usize = 14;
pub(super) const TREMOLO_MODE: usize = 15;
pub(super) const CHORUS: usize = 16;
pub(super) const CHORUS_RATE: usize = 17;
pub(super) const LEVEL: usize = 18;

pub(super) const PARAM_COUNT: usize = 19;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Tune", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Tine", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Bark", 0.0, 1.0, 0.45, Linear(Percent)),
    Param("Pickup", 0.0, 1.0, 0.35, Linear(Percent)),
    Param("Bell", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Bell Decay", 30.0, 3_000.0, 350.0, Log(Milliseconds)),
    Param("Hammer", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Velocity", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Decay", 300.0, 20_000.0, 5_000.0, Log(Milliseconds)),
    Param("Release", 10.0, 3_000.0, 180.0, Log(Milliseconds)),
    Param("Release Noise", 0.0, 1.0, 0.25, Linear(Percent)),
    Param("Drive", 0.0, 24.0, 3.0, Linear(Decibels)),
    Param("Tone", 500.0, 20_000.0, 9_000.0, Log(Hertz)),
    Param("Tremolo", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Tremolo Rate", 0.1, 12.0, 4.0, Log(Hertz)),
    Param("Tremolo Mode", 0.0, 1.0, 1.0, Choice(&TREMOLO_LABELS)),
    Param("Chorus", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Chorus Rate", 0.1, 5.0, 0.7, Log(Hertz)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];
