//! Hex FM parameter list. The index of an entry is its saved id: append
//! only, never reorder. Each operator has a block of `OP_STRIDE` entries named
//! `"Op N Field"`, then comes the modulation matrix (`"Op S to Op D"`, with
//! `"Op N Feedback"` on the diagonal), the filter and the output.

use super::config::{FILTER_LABELS, OPERATORS};
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps, Toggle};

/// Offsets inside one operator's block.
pub(super) const OP_RATIO: usize = 0;
pub(super) const OP_FINE: usize = 1;
pub(super) const OP_FIXED: usize = 2;
pub(super) const OP_FIXED_FREQ: usize = 3;
pub(super) const OP_LEVEL: usize = 4;
pub(super) const OP_VELOCITY: usize = 5;
pub(super) const OP_RING: usize = 6;
pub(super) const OP_ATTACK: usize = 7;
pub(super) const OP_STRIDE: usize = 11;

/// First matrix entry. Entry `MATRIX + dest * OPERATORS + source` is how far
/// operator `source` modulates operator `dest`.
pub(super) const MATRIX: usize = OP_STRIDE * OPERATORS;
pub(super) const FILTER_TYPE: usize = MATRIX + OPERATORS * OPERATORS;
pub(super) const FILTER_CUTOFF: usize = FILTER_TYPE + 1;
pub(super) const FILTER_RESONANCE: usize = FILTER_TYPE + 2;
pub(super) const FILTER_KEY: usize = FILTER_TYPE + 3;
pub(super) const FILTER_ENV: usize = FILTER_TYPE + 4;
pub(super) const FILTER_ATTACK: usize = FILTER_TYPE + 5;
pub(super) const POLYPHONY: usize = FILTER_TYPE + 9;
pub(super) const LEVEL: usize = FILTER_TYPE + 10;

pub(super) const PARAM_COUNT: usize = LEVEL + 1;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    // Operator 1.
    Param("Op 1 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 1 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 1 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 1 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 1 Level", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("Op 1 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 1 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 1 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 1 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 1 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Operator 2.
    Param("Op 2 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 2 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 2 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 2 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 2 Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 2 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 2 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 2 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 2 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Operator 3.
    Param("Op 3 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 3 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 3 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 3 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 3 Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 3 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 3 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 3 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 3 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Operator 4.
    Param("Op 4 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 4 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 4 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 4 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 4 Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 4 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 4 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 4 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 4 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Operator 5.
    Param("Op 5 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 5 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 5 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 5 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 5 Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 5 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 5 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 5 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 5 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Operator 6.
    Param("Op 6 Ratio", 0.125, 32.0, 1.0, Log(Unitless)),
    Param("Op 6 Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("Op 6 Fixed", 0.0, 1.0, 0.0, Toggle),
    Param("Op 6 Fixed Freq", 1.0, 20_000.0, 440.0, Log(Hertz)),
    Param("Op 6 Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Op 6 Ring", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Op 6 Decay", 1.0, 10_000.0, 600.0, Log(Milliseconds)),
    Param("Op 6 Sustain", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Op 6 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Matrix: row = destination, column = source.
    Param("Op 1 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 to Op 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 to Op 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 to Op 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 to Op 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 to Op 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 to Op 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 to Op 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 to Op 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 to Op 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 to Op 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 to Op 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 to Op 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 to Op 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 to Op 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 to Op 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 to Op 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 to Op 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 to Op 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 to Op 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 to Op 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 to Op 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 to Op 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 to Op 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 to Op 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 to Op 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 1 to Op 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 2 to Op 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 3 to Op 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 4 to Op 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 5 to Op 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Op 6 Feedback", 0.0, 1.0, 0.0, Linear(Percent)),
    // Filter.
    Param("Filter Type", 0.0, 3.0, 0.0, Choice(&FILTER_LABELS)),
    Param("Filter Cutoff", 20.0, 20_000.0, 8_000.0, Log(Hertz)),
    Param("Filter Resonance", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("Filter Key Track", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Filter Env Amount", -48.0, 48.0, 0.0, Linear(Semitones)),
    Param("Filter Attack", 0.5, 10_000.0, 2.0, Log(Milliseconds)),
    Param("Filter Decay", 1.0, 10_000.0, 400.0, Log(Milliseconds)),
    Param("Filter Sustain", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Filter Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    // Output.
    Param("Polyphony", 1.0, 16.0, 12.0, Steps(Unitless)),
    Param("Level", 0.0, 1.0, 0.6, Linear(Percent)),
];
