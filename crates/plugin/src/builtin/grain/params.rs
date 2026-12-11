//! Grain Cloud parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::{VOICES, WINDOW_LABELS};
use crate::ParamUnit::{Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps};

pub(super) const ROOT: usize = 0;
pub(super) const POSITION: usize = 1;
pub(super) const SPREAD: usize = 2;
pub(super) const SCAN: usize = 3;
pub(super) const SIZE: usize = 4;
pub(super) const DENSITY: usize = 5;
pub(super) const SPRAY: usize = 6;
pub(super) const PITCH: usize = 7;
pub(super) const PITCH_SPREAD: usize = 8;
pub(super) const REVERSE: usize = 9;
pub(super) const WINDOW: usize = 10;
pub(super) const STEREO: usize = 11;
pub(super) const ATTACK: usize = 12;
pub(super) const POLYPHONY: usize = 16;
pub(super) const LEVEL: usize = 17;

pub(super) const PARAM_COUNT: usize = 18;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Root Key (MIDI)", 0.0, 127.0, 57.0, Steps(Unitless)),
    Param("Position", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Position Spread", 0.0, 1.0, 0.05, Linear(Percent)),
    Param("Scan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Grain Size", 5.0, 500.0, 80.0, Log(Milliseconds)),
    Param("Density", 1.0, 200.0, 30.0, Log(Unitless)),
    Param("Spray", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Pitch", -24.0, 24.0, 0.0, Linear(Semitones)),
    Param("Pitch Spread", 0.0, 12.0, 0.0, Linear(Semitones)),
    Param("Reverse", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Window", 0.0, 3.0, 0.0, Choice(&WINDOW_LABELS)),
    Param("Stereo Spread", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Attack", 0.5, 10_000.0, 20.0, Log(Milliseconds)),
    Param("Decay", 1.0, 10_000.0, 500.0, Log(Milliseconds)),
    Param("Sustain", 0.0, 1.0, 0.85, Linear(Percent)),
    Param("Release", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Polyphony", 1.0, VOICES as f64, 6.0, Steps(Unitless)),
    Param("Level", 0.0, 1.0, 0.8, Linear(Percent)),
];
