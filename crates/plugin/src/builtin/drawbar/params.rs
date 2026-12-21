//! Drawbar parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::{
    DRAWBAR_MAX, PERC_DECAY_LABELS, PERC_HARMONIC_LABELS, PERC_VOLUME_LABELS, SPEED_LABELS,
    VIBRATO_LABELS,
};
use crate::ParamUnit::{self, Decibels, Hertz, Milliseconds, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps, Toggle};

pub(super) const TUNE: usize = 0;
/// The nine drawbars, 16' first, sit at `DRAWBAR_FIRST..DRAWBAR_FIRST + 9`.
pub(super) const DRAWBAR_FIRST: usize = 1;
pub(super) const PERCUSSION: usize = 10;
pub(super) const PERC_HARMONIC: usize = 11;
pub(super) const PERC_DECAY: usize = 12;
pub(super) const PERC_VOLUME: usize = 13;
pub(super) const KEY_CLICK: usize = 14;
pub(super) const VIBRATO: usize = 15;
pub(super) const VIBRATO_RATE: usize = 16;
pub(super) const DRIVE: usize = 17;
pub(super) const TONE: usize = 18;
pub(super) const ROTARY: usize = 19;
pub(super) const SPEED: usize = 20;
pub(super) const HORN_SLOW: usize = 21;
pub(super) const HORN_FAST: usize = 22;
pub(super) const DRUM_SLOW: usize = 23;
pub(super) const DRUM_FAST: usize = 24;
pub(super) const HORN_RAMP: usize = 25;
pub(super) const DRUM_RAMP: usize = 26;
pub(super) const BALANCE: usize = 27;
pub(super) const SPREAD: usize = 28;
pub(super) const LEAKAGE: usize = 29;
pub(super) const LEVEL: usize = 30;

pub(super) const PARAM_COUNT: usize = 31;

const fn drawbar(name: &'static str, default: f64) -> Param {
    Param(name, 0.0, DRAWBAR_MAX, default, Steps(ParamUnit::None))
}

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Tune", -12.0, 12.0, 0.0, Steps(Semitones)),
    drawbar("Drawbar 16'", 8.0),
    drawbar("Drawbar 5 1/3'", 8.0),
    drawbar("Drawbar 8'", 8.0),
    drawbar("Drawbar 4'", 0.0),
    drawbar("Drawbar 2 2/3'", 0.0),
    drawbar("Drawbar 2'", 0.0),
    drawbar("Drawbar 1 3/5'", 0.0),
    drawbar("Drawbar 1 1/3'", 0.0),
    drawbar("Drawbar 1'", 0.0),
    Param("Percussion", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Perc Harmonic",
        0.0,
        1.0,
        0.0,
        Choice(&PERC_HARMONIC_LABELS),
    ),
    Param("Perc Decay", 0.0, 1.0, 0.0, Choice(&PERC_DECAY_LABELS)),
    Param("Perc Volume", 0.0, 1.0, 1.0, Choice(&PERC_VOLUME_LABELS)),
    Param("Key Click", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Vibrato", 0.0, 6.0, 6.0, Choice(&VIBRATO_LABELS)),
    Param("Vibrato Rate", 4.0, 9.0, 6.9, Linear(Hertz)),
    Param("Drive", 0.0, 30.0, 3.0, Linear(Decibels)),
    Param("Tone", 1_000.0, 20_000.0, 9_000.0, Log(Hertz)),
    Param("Rotary", 0.0, 1.0, 1.0, Toggle),
    Param("Speed", 0.0, 1.0, 0.0, Choice(&SPEED_LABELS)),
    Param("Horn Slow", 0.1, 2.0, 0.8, Log(Hertz)),
    Param("Horn Fast", 3.0, 9.0, 6.8, Linear(Hertz)),
    Param("Drum Slow", 0.1, 2.0, 0.7, Log(Hertz)),
    Param("Drum Fast", 3.0, 9.0, 5.9, Linear(Hertz)),
    Param("Horn Ramp", 100.0, 5_000.0, 800.0, Log(Milliseconds)),
    Param("Drum Ramp", 300.0, 10_000.0, 4_000.0, Log(Milliseconds)),
    Param("Balance", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Spread", 0.0, 1.0, 0.8, Linear(Percent)),
    Param("Leakage", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];
