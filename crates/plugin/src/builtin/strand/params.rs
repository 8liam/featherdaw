//! Strand parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::MODE_LABELS;
use crate::ParamUnit::{Milliseconds, None as Unitless, Percent};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps};

pub(super) const MODE: usize = 0;
pub(super) const DECAY: usize = 1;
pub(super) const DAMPING: usize = 2;
pub(super) const POSITION: usize = 3;
pub(super) const HARDNESS: usize = 4;
pub(super) const BODY_MIX: usize = 5;
pub(super) const BODY_SIZE: usize = 6;
pub(super) const BOW_PRESSURE: usize = 7;
pub(super) const BOW_SPEED: usize = 8;
pub(super) const BOW_ATTACK: usize = 9;
pub(super) const BOW_RELEASE: usize = 10;
pub(super) const RELEASE: usize = 11;
pub(super) const VELOCITY: usize = 12;
pub(super) const POLYPHONY: usize = 13;
pub(super) const LEVEL: usize = 14;

pub(super) const PARAM_COUNT: usize = 15;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Mode", 0.0, 1.0, 0.0, Choice(&MODE_LABELS)),
    Param("Decay", 50.0, 30_000.0, 3_000.0, Log(Milliseconds)),
    Param("Damping", 0.0, 1.0, 0.45, Linear(Percent)),
    Param("Pick Position", 0.02, 0.5, 0.15, Linear(Percent)),
    Param("Pick Hardness", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Body Mix", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Body Size", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Bow Pressure", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Bow Speed", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Bow Attack", 1.0, 5_000.0, 120.0, Log(Milliseconds)),
    Param("Bow Release", 1.0, 5_000.0, 250.0, Log(Milliseconds)),
    Param("Release", 5.0, 5_000.0, 250.0, Log(Milliseconds)),
    Param("Velocity", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Polyphony", 1.0, 16.0, 8.0, Steps(Unitless)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];
