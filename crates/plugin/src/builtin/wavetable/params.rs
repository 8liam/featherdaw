//! Wavetable parameter list. The index of an entry is its saved id: append
//! only, never reorder. Each oscillator has a block of `OSC_STRIDE` entries
//! named `"Osc 1 Field"` and `"Osc 2 Field"`, then come the sub, noise,
//! filter, envelopes, LFOs, the modulation matrix and the voice settings.
//! Ids from `OSC_EXTRA` on were appended: the oscillators' imported table,
//! warp and blend, the second filter and Env 3.

use super::config::*;
use crate::ParamId;
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::dsp::NOTE_LABELS;
use crate::builtin::instrument::{Param, Scale};
use crate::builtin::wavetable_file::IMPORTED;
use Scale::{Choice, Linear, Log, Steps, Toggle};

/// Offsets inside one oscillator's block.
pub(super) const OSC_ON: usize = 0;
pub(super) const OSC_TABLE: usize = 1;
pub(super) const OSC_POSITION: usize = 2;
pub(super) const OSC_OCTAVE: usize = 3;
pub(super) const OSC_SEMI: usize = 4;
pub(super) const OSC_FINE: usize = 5;
pub(super) const OSC_UNISON: usize = 6;
pub(super) const OSC_DETUNE: usize = 7;
pub(super) const OSC_SPREAD: usize = 8;
pub(super) const OSC_LEVEL: usize = 9;
pub(super) const OSC_PAN: usize = 10;
pub(super) const OSC_RANDOM_PHASE: usize = 11;
pub(super) const OSC_STRIDE: usize = 12;

/// The id of field `offset` of oscillator `osc`.
pub(super) const fn osc(osc: usize, offset: usize) -> usize {
    osc * OSC_STRIDE + offset
}

pub(super) const SUB_LEVEL: usize = OSC_STRIDE * OSCILLATORS;
pub(super) const SUB_OCTAVE: usize = SUB_LEVEL + 1;
pub(super) const SUB_SHAPE: usize = SUB_LEVEL + 2;
pub(super) const NOISE_LEVEL: usize = SUB_LEVEL + 3;
pub(super) const NOISE_COLOR: usize = SUB_LEVEL + 4;
pub(super) const FILTER_MODE: usize = SUB_LEVEL + 5;
pub(super) const FILTER_SLOPE: usize = FILTER_MODE + 1;
pub(super) const FILTER_CUTOFF: usize = FILTER_MODE + 2;
pub(super) const FILTER_RESONANCE: usize = FILTER_MODE + 3;
pub(super) const FILTER_DRIVE: usize = FILTER_MODE + 4;
pub(super) const FILTER_KEY: usize = FILTER_MODE + 5;
pub(super) const FILTER_ENV: usize = FILTER_MODE + 6;
/// Attack, decay, sustain and release of each envelope.
pub(super) const ENV: usize = FILTER_MODE + 7;
pub(super) const ENV_STRIDE: usize = 4;
/// First parameter of the LFOs; each has shape, rate, sync and retrigger.
pub(super) const LFO: usize = ENV + ENV_STRIDE * ENVELOPES;
pub(super) const LFO_STRIDE: usize = 4;
pub(super) const LFO_SHAPE: usize = 0;
pub(super) const LFO_RATE: usize = 1;
pub(super) const LFO_SYNC: usize = 2;
pub(super) const LFO_RETRIGGER: usize = 3;
/// First parameter of the matrix; each slot has source, destination and
/// amount.
pub(super) const MOD: usize = LFO + LFO_STRIDE * LFOS;
pub(super) const MOD_STRIDE: usize = 3;
pub(super) const MOD_SOURCE: usize = 0;
pub(super) const MOD_DEST: usize = 1;
pub(super) const MOD_AMOUNT: usize = 2;
pub(super) const VOICE_MODE: usize = MOD + MOD_STRIDE * MOD_SLOTS;
pub(super) const GLIDE: usize = VOICE_MODE + 1;
pub(super) const POLYPHONY: usize = VOICE_MODE + 2;
pub(super) const VELOCITY: usize = VOICE_MODE + 3;
pub(super) const LEVEL: usize = VOICE_MODE + 4;

/// First appended parameter of the oscillators; each has the imported table
/// switch, warp mode, warp and blend.
pub(super) const OSC_EXTRA: usize = LEVEL + 1;
pub(super) const OSC_EXTRA_STRIDE: usize = 4;
pub(super) const OSC_IMPORTED: usize = 0;
pub(super) const OSC_WARP_MODE: usize = 1;
pub(super) const OSC_WARP: usize = 2;
pub(super) const OSC_BLEND: usize = 3;
pub(super) const FILTER_2_ON: usize = OSC_EXTRA + OSC_EXTRA_STRIDE * OSCILLATORS;
/// The second filter's fields, in the order of the first one's.
pub(super) const FILTER_2: usize = FILTER_2_ON + 1;
pub(super) const FILTER_ROUTING: usize = FILTER_2 + (ENV - FILTER_MODE);
pub(super) const ENV_3: usize = FILTER_ROUTING + 1;

pub(super) const PARAM_COUNT: usize = ENV_3 + ENV_STRIDE;

/// The id of appended field `offset` of oscillator `osc`.
pub(super) const fn osc_extra(osc: usize, offset: usize) -> usize {
    OSC_EXTRA + osc * OSC_EXTRA_STRIDE + offset
}

/// The switches that play an imported file, and their on value.
pub(in crate::builtin) const FILE_PARAMS: ([ParamId; IMPORTED], f64) = (
    [
        ParamId(osc_extra(0, OSC_IMPORTED) as u32),
        ParamId(osc_extra(1, OSC_IMPORTED) as u32),
    ],
    1.0,
);

macro_rules! oscillator {
    ($n:literal, $on:expr, $table:expr) => {
        [
            Param(concat!("Osc ", $n, " On"), 0.0, 1.0, $on, Toggle),
            Param(
                concat!("Osc ", $n, " Table"),
                0.0,
                (TABLE_COUNT - 1) as f64,
                $table,
                Choice(&TABLE_LABELS),
            ),
            Param(
                concat!("Osc ", $n, " Position"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Octave"),
                -3.0,
                3.0,
                0.0,
                Steps(Unitless),
            ),
            Param(
                concat!("Osc ", $n, " Semi"),
                -12.0,
                12.0,
                0.0,
                Steps(Semitones),
            ),
            Param(
                concat!("Osc ", $n, " Fine (cents)"),
                -100.0,
                100.0,
                0.0,
                Linear(Unitless),
            ),
            Param(
                concat!("Osc ", $n, " Unison"),
                1.0,
                MAX_UNISON as f64,
                1.0,
                Steps(Unitless),
            ),
            Param(
                concat!("Osc ", $n, " Detune (cents)"),
                0.0,
                100.0,
                15.0,
                Linear(Unitless),
            ),
            Param(
                concat!("Osc ", $n, " Spread"),
                0.0,
                1.0,
                0.7,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Level"),
                0.0,
                1.0,
                0.8,
                Linear(Percent),
            ),
            Param(concat!("Osc ", $n, " Pan"), -1.0, 1.0, 0.0, Linear(Percent)),
            Param(concat!("Osc ", $n, " Random Phase"), 0.0, 1.0, 1.0, Toggle),
        ]
    };
}

macro_rules! oscillator_extra {
    ($n:literal) => {
        [
            Param(concat!("Osc ", $n, " Imported"), 0.0, 1.0, 0.0, Toggle),
            Param(
                concat!("Osc ", $n, " Warp Mode"),
                0.0,
                (WARP_MODES.len() - 1) as f64,
                0.0,
                Choice(&WARP_MODES),
            ),
            Param(concat!("Osc ", $n, " Warp"), 0.0, 1.0, 0.0, Linear(Percent)),
            Param(
                concat!("Osc ", $n, " Blend"),
                0.0,
                1.0,
                1.0,
                Linear(Percent),
            ),
        ]
    };
}

macro_rules! filter {
    ($prefix:literal) => {
        [
            Param(
                concat!($prefix, " Mode"),
                0.0,
                2.0,
                0.0,
                Choice(&FILTER_MODES),
            ),
            Param(
                concat!($prefix, " Slope"),
                0.0,
                1.0,
                0.0,
                Choice(&FILTER_SLOPES),
            ),
            Param(
                concat!($prefix, " Cutoff"),
                20.0,
                20_000.0,
                12_000.0,
                Log(Hertz),
            ),
            Param(
                concat!($prefix, " Resonance"),
                0.0,
                1.0,
                0.1,
                Linear(Percent),
            ),
            Param(concat!($prefix, " Drive"), 0.0, 1.0, 0.0, Linear(Percent)),
            Param(
                concat!($prefix, " Key Track"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
            Param(
                concat!($prefix, " Env Amount"),
                -48.0,
                48.0,
                0.0,
                Linear(Semitones),
            ),
        ]
    };
}

macro_rules! envelope {
    ($prefix:literal, $attack:expr, $decay:expr, $sustain:expr, $release:expr) => {
        [
            Param(
                concat!($prefix, " Attack"),
                0.5,
                10_000.0,
                $attack,
                Log(Milliseconds),
            ),
            Param(
                concat!($prefix, " Decay"),
                1.0,
                10_000.0,
                $decay,
                Log(Milliseconds),
            ),
            Param(
                concat!($prefix, " Sustain"),
                0.0,
                1.0,
                $sustain,
                Linear(Percent),
            ),
            Param(
                concat!($prefix, " Release"),
                1.0,
                10_000.0,
                $release,
                Log(Milliseconds),
            ),
        ]
    };
}

macro_rules! lfo {
    ($n:literal) => {
        [
            Param(
                concat!("LFO ", $n, " Shape"),
                0.0,
                (LFO_SHAPES.len() - 1) as f64,
                0.0,
                Choice(&LFO_SHAPES),
            ),
            Param(concat!("LFO ", $n, " Rate"), 0.02, 30.0, 2.0, Log(Hertz)),
            Param(
                concat!("LFO ", $n, " Sync"),
                0.0,
                (NOTE_LABELS.len() - 1) as f64,
                0.0,
                Choice(&NOTE_LABELS),
            ),
            Param(concat!("LFO ", $n, " Retrigger"), 0.0, 1.0, 1.0, Toggle),
        ]
    };
}

macro_rules! mod_slot {
    ($n:literal) => {
        [
            Param(
                concat!("Mod ", $n, " Source"),
                0.0,
                (MOD_SOURCES.len() - 1) as f64,
                0.0,
                Choice(&MOD_SOURCES),
            ),
            Param(
                concat!("Mod ", $n, " Destination"),
                0.0,
                (DEST_COUNT - 1) as f64,
                0.0,
                Choice(&MOD_DESTINATIONS),
            ),
            Param(
                concat!("Mod ", $n, " Amount"),
                -1.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
        ]
    };
}

const OSC_SPECS: [[Param; OSC_STRIDE]; OSCILLATORS] =
    [oscillator!("1", 1.0, 0.0), oscillator!("2", 0.0, 1.0)];

const SOURCE_SPECS: [Param; FILTER_MODE - SUB_LEVEL] = [
    Param("Sub Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Sub Octave", 0.0, 1.0, 0.0, Choice(&SUB_OCTAVES)),
    Param("Sub Shape", 0.0, 2.0, 0.0, Choice(&SUB_SHAPES)),
    Param("Noise Level", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Noise Color", 0.0, 1.0, 1.0, Linear(Percent)),
];

const FILTER_SPECS: [[Param; ENV - FILTER_MODE]; FILTERS] =
    [filter!("Filter"), filter!("Filter 2")];

const FILTER_2_SWITCH: Param = Param("Filter 2 On", 0.0, 1.0, 0.0, Toggle);
const ROUTING_SPEC: Param = Param(
    "Filter Routing",
    0.0,
    (FILTER_ROUTINGS.len() - 1) as f64,
    0.0,
    Choice(&FILTER_ROUTINGS),
);

const OSC_EXTRA_SPECS: [[Param; OSC_EXTRA_STRIDE]; OSCILLATORS] =
    [oscillator_extra!("1"), oscillator_extra!("2")];

const ENV_SPECS: [[Param; ENV_STRIDE]; ENVELOPES] = [
    envelope!("Amp", 3.0, 400.0, 0.8, 300.0),
    envelope!("Env 2", 3.0, 500.0, 0.3, 400.0),
];

const ENV_3_SPECS: [Param; ENV_STRIDE] = envelope!("Env 3", 3.0, 500.0, 0.3, 400.0);

const LFO_SPECS: [[Param; LFO_STRIDE]; LFOS] = [lfo!("1"), lfo!("2")];

const MOD_SPECS: [[Param; MOD_STRIDE]; MOD_SLOTS] = [
    mod_slot!("1"),
    mod_slot!("2"),
    mod_slot!("3"),
    mod_slot!("4"),
    mod_slot!("5"),
    mod_slot!("6"),
    mod_slot!("7"),
    mod_slot!("8"),
];

const VOICE_SPECS: [Param; OSC_EXTRA - VOICE_MODE] = [
    Param(
        "Voice Mode",
        0.0,
        (VOICE_MODES.len() - 1) as f64,
        0.0,
        Choice(&VOICE_MODES),
    ),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Polyphony", 1.0, VOICES as f64, 12.0, Steps(Unitless)),
    Param("Velocity", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];

/// Every parameter, in id order.
pub(super) const SPECS: [Param; PARAM_COUNT] = {
    let placeholder = Param("", 0.0, 0.0, 0.0, Toggle);
    let mut specs = [placeholder; PARAM_COUNT];
    let mut index = 0;
    while index < PARAM_COUNT {
        specs[index] = if index < SUB_LEVEL {
            OSC_SPECS[index / OSC_STRIDE][index % OSC_STRIDE]
        } else if index < FILTER_MODE {
            SOURCE_SPECS[index - SUB_LEVEL]
        } else if index < ENV {
            FILTER_SPECS[0][index - FILTER_MODE]
        } else if index < LFO {
            ENV_SPECS[(index - ENV) / ENV_STRIDE][(index - ENV) % ENV_STRIDE]
        } else if index < MOD {
            LFO_SPECS[(index - LFO) / LFO_STRIDE][(index - LFO) % LFO_STRIDE]
        } else if index < VOICE_MODE {
            MOD_SPECS[(index - MOD) / MOD_STRIDE][(index - MOD) % MOD_STRIDE]
        } else if index < OSC_EXTRA {
            VOICE_SPECS[index - VOICE_MODE]
        } else if index < FILTER_2_ON {
            OSC_EXTRA_SPECS[(index - OSC_EXTRA) / OSC_EXTRA_STRIDE]
                [(index - OSC_EXTRA) % OSC_EXTRA_STRIDE]
        } else if index == FILTER_2_ON {
            FILTER_2_SWITCH
        } else if index < FILTER_ROUTING {
            FILTER_SPECS[1][index - FILTER_2]
        } else if index == FILTER_ROUTING {
            ROUTING_SPEC
        } else {
            ENV_3_SPECS[index - ENV_3]
        };
        index += 1;
    }
    specs
};
