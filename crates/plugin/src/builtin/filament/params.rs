//! Filament parameter list. The index of an entry is its saved id: append
//! only, never reorder.

use super::config::*;
use crate::ParamId;
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::dsp::NOTE_LABELS;
use crate::builtin::instrument::{Param, Scale, param_id};
use Scale::{Choice, Linear, Log, Steps, Toggle};

const fn choice(name: &'static str, labels: &'static [&'static str], default: f64) -> Param {
    Param(
        name,
        0.0,
        (labels.len() - 1) as f64,
        default,
        Choice(labels),
    )
}

const fn share(name: &'static str, default: f64) -> Param {
    Param(name, 0.0, 1.0, default, Linear(Percent))
}

const fn both_ways(name: &'static str) -> Param {
    Param(name, -1.0, 1.0, 0.0, Linear(Percent))
}

const fn time(name: &'static str, default: f64) -> Param {
    Param(name, 0.5, 10_000.0, default, Log(Milliseconds))
}

const fn shape_gain(name: &'static str) -> Param {
    Param(
        name,
        SHAPE_DB.0,
        SHAPE_DB.1,
        0.0,
        Linear(crate::ParamUnit::Decibels),
    )
}

/// Every parameter, in id order.
pub(super) const SPECS: [Param; 82] = [
    choice("Source", &SOURCES, 0.0),
    share("Scan Position", 0.0),
    Param("Scan Speed", -2.0, 2.0, 1.0, Linear(Percent)),
    Param("Freeze", 0.0, 1.0, 0.0, Toggle),
    choice("Scan Mode", &SCAN_MODES, 1.0),
    Param("Auto Root", 0.0, 1.0, 1.0, Toggle),
    Param("Root Key (MIDI)", 0.0, 127.0, 60.0, Steps(Unitless)),
    Param("Transpose", -48.0, 48.0, 0.0, Steps(Semitones)),
    Param("Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    share("Pitch Follow", 1.0),
    share("Formant Keep", 0.0),
    Param("Formant Shift", -24.0, 24.0, 0.0, Linear(Semitones)),
    Param(
        "Partials",
        1.0,
        MAX_PARTIALS as f64,
        MAX_PARTIALS as f64,
        Steps(Unitless),
    ),
    both_ways("Harmonic Stretch"),
    both_ways("Noise Balance"),
    Param("Blur", 0.0, 5_000.0, 0.0, Linear(Milliseconds)),
    share("Phase Random", 0.25),
    Param("Cutoff", 20.0, 20_000.0, 20_000.0, Log(Hertz)),
    share("Resonance", 0.0),
    Param("Filter Slope", 6.0, 96.0, 24.0, Linear(Unitless)),
    share("Key Track", 0.0),
    Param("Filter Env", -96.0, 96.0, 0.0, Linear(Semitones)),
    share("Shape Amount", 1.0),
    share("Shape 1 Place", 0.0),
    shape_gain("Shape 1 Gain"),
    share("Shape 2 Place", 0.2),
    shape_gain("Shape 2 Gain"),
    share("Shape 3 Place", 0.4),
    shape_gain("Shape 3 Gain"),
    share("Shape 4 Place", 0.6),
    shape_gain("Shape 4 Gain"),
    share("Shape 5 Place", 0.8),
    shape_gain("Shape 5 Gain"),
    share("Shape 6 Place", 1.0),
    shape_gain("Shape 6 Gain"),
    choice("Ripple Mode", &RIPPLE_MODES, 0.0),
    share("Ripple Depth", 0.0),
    Param("Ripple Density", 0.05, 8.0, 1.0, Log(Unitless)),
    Param("Ripple Rate", -10.0, 10.0, 0.2, Linear(Hertz)),
    share("Ripple Offset", 0.0),
    Param("Unison", 1.0, MAX_UNISON as f64, 1.0, Steps(Unitless)),
    Param("Detune (cents)", 0.0, 100.0, 15.0, Linear(Unitless)),
    share("Spread", 0.7),
    time("Amp Attack", 5.0),
    time("Amp Decay", 400.0),
    share("Amp Sustain", 1.0),
    time("Amp Release", 250.0),
    time("Env 2 Attack", 5.0),
    time("Env 2 Decay", 600.0),
    share("Env 2 Sustain", 0.0),
    time("Env 2 Release", 300.0),
    choice("LFO 1 Shape", &LFO_SHAPES, 0.0),
    Param("LFO 1 Rate", 0.02, 30.0, 2.0, Log(Hertz)),
    choice("LFO 1 Sync", &NOTE_LABELS, 0.0),
    Param("LFO 1 Retrigger", 0.0, 1.0, 1.0, Toggle),
    choice("LFO 2 Shape", &LFO_SHAPES, 0.0),
    Param("LFO 2 Rate", 0.02, 30.0, 0.3, Log(Hertz)),
    choice("LFO 2 Sync", &NOTE_LABELS, 0.0),
    Param("LFO 2 Retrigger", 0.0, 1.0, 0.0, Toggle),
    choice("Mod 1 Source", &MOD_SOURCES, 0.0),
    choice("Mod 1 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 1 Amount"),
    choice("Mod 2 Source", &MOD_SOURCES, 0.0),
    choice("Mod 2 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 2 Amount"),
    choice("Mod 3 Source", &MOD_SOURCES, 0.0),
    choice("Mod 3 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 3 Amount"),
    choice("Mod 4 Source", &MOD_SOURCES, 0.0),
    choice("Mod 4 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 4 Amount"),
    choice("Mod 5 Source", &MOD_SOURCES, 0.0),
    choice("Mod 5 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 5 Amount"),
    choice("Mod 6 Source", &MOD_SOURCES, 0.0),
    choice("Mod 6 Destination", &MOD_DESTINATIONS, 0.0),
    both_ways("Mod 6 Amount"),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Polyphony", 1.0, VOICES as f64, 8.0, Steps(Unitless)),
    share("Velocity", 0.5),
    both_ways("Pan"),
    share("Level", 0.7),
];

pub(super) const PARAM_COUNT: usize = SPECS.len();

const fn id(name: &str) -> usize {
    param_id(&SPECS, name).0 as usize
}

pub(super) const SOURCE: usize = id("Source");
pub(super) const SCAN_POSITION: usize = id("Scan Position");
pub(super) const SCAN_SPEED: usize = id("Scan Speed");
pub(super) const FREEZE: usize = id("Freeze");
pub(super) const SCAN_MODE: usize = id("Scan Mode");
pub(super) const AUTO_ROOT: usize = id("Auto Root");
pub(super) const ROOT_KEY: usize = id("Root Key (MIDI)");
pub(super) const TRANSPOSE: usize = id("Transpose");
pub(super) const FINE: usize = id("Fine (cents)");
pub(super) const PITCH_FOLLOW: usize = id("Pitch Follow");
pub(super) const FORMANT_KEEP: usize = id("Formant Keep");
pub(super) const FORMANT_SHIFT: usize = id("Formant Shift");
pub(super) const PARTIALS: usize = id("Partials");
pub(super) const STRETCH: usize = id("Harmonic Stretch");
pub(super) const NOISE_BALANCE: usize = id("Noise Balance");
pub(super) const BLUR: usize = id("Blur");
pub(super) const PHASE_RANDOM: usize = id("Phase Random");
pub(super) const CUTOFF: usize = id("Cutoff");
pub(super) const RESONANCE: usize = id("Resonance");
pub(super) const FILTER_SLOPE: usize = id("Filter Slope");
pub(super) const KEY_TRACK: usize = id("Key Track");
pub(super) const FILTER_ENV: usize = id("Filter Env");
pub(super) const SHAPE_AMOUNT: usize = id("Shape Amount");
/// First of the drawn filter's points; each has a place and a gain.
pub(super) const SHAPE: usize = id("Shape 1 Place");
pub(super) const SHAPE_STRIDE: usize = 2;
pub(super) const RIPPLE_MODE: usize = id("Ripple Mode");
pub(super) const RIPPLE_DEPTH: usize = id("Ripple Depth");
pub(super) const RIPPLE_DENSITY: usize = id("Ripple Density");
pub(super) const RIPPLE_RATE: usize = id("Ripple Rate");
pub(super) const RIPPLE_OFFSET: usize = id("Ripple Offset");
pub(super) const UNISON: usize = id("Unison");
pub(super) const DETUNE: usize = id("Detune (cents)");
pub(super) const SPREAD: usize = id("Spread");
/// Attack, decay, sustain and release of each envelope.
pub(super) const AMP_ENV: usize = id("Amp Attack");
pub(super) const ENV_2: usize = id("Env 2 Attack");
/// First of the LFOs; each has shape, rate, sync and retrigger.
pub(super) const LFO: usize = id("LFO 1 Shape");
pub(super) const LFO_STRIDE: usize = 4;
pub(super) const LFO_SHAPE: usize = 0;
pub(super) const LFO_RATE: usize = 1;
pub(super) const LFO_SYNC: usize = 2;
pub(super) const LFO_RETRIGGER: usize = 3;
/// First of the matrix; each row has source, destination and amount.
pub(super) const MOD: usize = id("Mod 1 Source");
pub(super) const MOD_STRIDE: usize = 3;
pub(super) const GLIDE: usize = id("Glide");
pub(super) const POLYPHONY: usize = id("Polyphony");
pub(super) const VELOCITY: usize = id("Velocity");
pub(super) const PAN: usize = id("Pan");
pub(super) const LEVEL: usize = id("Level");

/// The parameter and value that play a loaded file.
pub(super) const PLAYS_FILE: (ParamId, f64) = (ParamId(SOURCE as u32), SOURCE_FILE as f64);
