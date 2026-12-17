//! Thump parameter list. The index of an entry is its saved id: append only,
//! never reorder.

use super::config::GLIDE_LABELS;
use crate::ParamUnit::{Decibels, Hertz, Milliseconds, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps};

pub(super) const TUNE: usize = 0;
pub(super) const BODY: usize = 1;
pub(super) const SHAPE: usize = 2;
pub(super) const DROP: usize = 3;
pub(super) const DROP_TIME: usize = 4;
pub(super) const HOLD: usize = 5;
pub(super) const DECAY: usize = 6;
pub(super) const RELEASE: usize = 7;
pub(super) const GLIDE: usize = 8;
pub(super) const GLIDE_MODE: usize = 9;
pub(super) const DRIVE: usize = 10;
pub(super) const TONE: usize = 11;
pub(super) const KICK_LEVEL: usize = 12;
pub(super) const KICK_PUNCH: usize = 13;
pub(super) const KICK_OFFSET: usize = 14;
pub(super) const KICK_PITCH: usize = 15;
pub(super) const LEVEL: usize = 16;

pub(super) const PARAM_COUNT: usize = 17;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Tune", -24.0, 24.0, 0.0, Steps(Semitones)),
    Param("Body", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("Shape", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Drop", 0.0, 36.0, 7.0, Linear(Semitones)),
    Param("Drop Time", 1.0, 200.0, 40.0, Log(Milliseconds)),
    Param("Hold", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Decay", 20.0, 8_000.0, 1_800.0, Log(Milliseconds)),
    Param("Release", 5.0, 2_000.0, 120.0, Log(Milliseconds)),
    Param("Glide", 0.0, 1_000.0, 80.0, Linear(Milliseconds)),
    Param("Glide Mode", 0.0, 1.0, 0.0, Choice(&GLIDE_LABELS)),
    Param("Drive", 0.0, 36.0, 3.0, Linear(Decibels)),
    Param("Tone", 200.0, 20_000.0, 8_000.0, Log(Hertz)),
    Param("Kick Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Kick Punch", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Kick Offset", 0.0, 30.0, 8.0, Linear(Milliseconds)),
    Param("Kick Pitch", -24.0, 24.0, 0.0, Steps(Semitones)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];
