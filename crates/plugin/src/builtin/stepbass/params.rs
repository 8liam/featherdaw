//! Step Bass parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::{RATE_LABELS, STEPS, WAVE_LABELS};
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps, Toggle};

pub(super) const WAVE: usize = 0;
pub(super) const TUNE: usize = 1;
pub(super) const CUTOFF: usize = 2;
pub(super) const RESONANCE: usize = 3;
pub(super) const ENV_MOD: usize = 4;
pub(super) const DECAY: usize = 5;
pub(super) const ACCENT: usize = 6;
pub(super) const SLIDE: usize = 7;
pub(super) const DRIVE: usize = 8;
pub(super) const SEQUENCER: usize = 9;
pub(super) const RATE: usize = 10;
pub(super) const LENGTH: usize = 11;
pub(super) const GATE: usize = 12;
pub(super) const LEVEL: usize = 13;
/// First step entry. Step `n` has `STEP_STRIDE` entries from
/// `STEP + n * STEP_STRIDE`: note, on, accent, slide.
pub(super) const STEP: usize = 14;
pub(super) const STEP_NOTE: usize = 0;
pub(super) const STEP_ON: usize = 1;
pub(super) const STEP_ACCENT: usize = 2;
pub(super) const STEP_SLIDE: usize = 3;
pub(super) const STEP_STRIDE: usize = 4;

pub(super) const PARAM_COUNT: usize = STEP + STEPS * STEP_STRIDE;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    Param("Wave", 0.0, 1.0, 0.0, Choice(&WAVE_LABELS)),
    Param("Tune", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Cutoff", 30.0, 12_000.0, 500.0, Log(Hertz)),
    Param("Resonance", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Env Mod", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Decay", 30.0, 3_000.0, 300.0, Log(Milliseconds)),
    Param("Accent", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Slide", 10.0, 500.0, 60.0, Log(Milliseconds)),
    Param("Drive", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("Sequencer", 0.0, 1.0, 0.0, Toggle),
    Param("Step Rate", 0.0, 3.0, 1.0, Choice(&RATE_LABELS)),
    Param("Length", 1.0, 16.0, 16.0, Steps(Unitless)),
    Param("Gate", 0.05, 1.0, 0.5, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Step 1 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 1 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 1 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 1 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 2 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 2 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 2 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 2 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 3 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 3 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 3 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 3 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 4 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 4 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 4 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 4 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 5 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 5 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 5 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 5 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 6 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 6 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 6 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 6 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 7 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 7 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 7 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 7 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 8 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 8 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 8 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 8 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 9 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 9 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 9 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 9 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 10 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 10 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 10 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 10 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 11 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 11 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 11 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 11 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 12 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 12 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 12 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 12 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 13 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 13 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 13 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 13 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 14 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 14 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 14 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 14 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 15 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 15 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 15 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 15 Slide", 0.0, 1.0, 0.0, Toggle),
    Param("Step 16 Note", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("Step 16 On", 0.0, 1.0, 1.0, Toggle),
    Param("Step 16 Accent", 0.0, 1.0, 0.0, Toggle),
    Param("Step 16 Slide", 0.0, 1.0, 0.0, Toggle),
];
