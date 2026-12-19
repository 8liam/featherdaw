//! Xenology parameter list. The index of an entry is its saved id: append
//! only, never reorder. Each partial has a block of `PARTIAL_STRIDE` entries
//! named `"P1 Field"` to `"P4 Field"`, then come the pair structures, the
//! common voice settings, the macros, the modulation matrix and the effects.

use super::config::*;
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::dsp::NOTE_LABELS;
use crate::builtin::instrument::{Param, Scale};
use Scale::{Choice, Linear, Log, Steps, Toggle};

/// Offsets inside one partial's block.
pub(super) const P_ON: usize = 0;
pub(super) const P_WAVE: usize = 1;
pub(super) const P_WAVE_MOD: usize = 2;
pub(super) const P_LEVEL: usize = 3;
pub(super) const P_PAN: usize = 4;
pub(super) const P_COARSE: usize = 5;
pub(super) const P_FINE: usize = 6;
pub(super) const P_KEY_LOW: usize = 7;
pub(super) const P_KEY_HIGH: usize = 8;
pub(super) const P_VEL_LOW: usize = 9;
pub(super) const P_VEL_HIGH: usize = 10;
pub(super) const P_VEL_SENS: usize = 11;
pub(super) const P_PITCH_DEPTH: usize = 12;
/// Pitch envelope attack, decay and release.
pub(super) const P_PITCH_ENV: usize = 13;
pub(super) const P_FILTER_TYPE: usize = 16;
pub(super) const P_CUTOFF: usize = 17;
pub(super) const P_RESONANCE: usize = 18;
pub(super) const P_KEY_FOLLOW: usize = 19;
pub(super) const P_FILTER_ENV: usize = 20;
/// Filter envelope attack, decay, sustain and release.
pub(super) const P_FILTER_ADSR: usize = 21;
/// Amp envelope attack, decay, sustain and release.
pub(super) const P_AMP_ADSR: usize = 25;
/// First parameter of each LFO inside the partial's block.
pub(super) const P_LFO: [usize; LFOS] = [29, 37];
/// Offsets inside one LFO's block.
pub(super) const LFO_SHAPE: usize = 0;
pub(super) const LFO_RATE: usize = 1;
pub(super) const LFO_SYNC: usize = 2;
pub(super) const LFO_FADE: usize = 3;
pub(super) const LFO_PITCH: usize = 4;
pub(super) const LFO_FILTER: usize = 5;
pub(super) const LFO_AMP: usize = 6;
pub(super) const LFO_PAN: usize = 7;
pub(super) const PARTIAL_STRIDE: usize = 45;

/// The id of field `offset` of partial `partial`.
pub(super) const fn partial(partial: usize, offset: usize) -> usize {
    partial * PARTIAL_STRIDE + offset
}

/// Structure type and amount of pairs 1-2 and 3-4.
pub(super) const STRUCTURE: [usize; 2] = [180, 182];
pub(super) const VOICE_MODE: usize = 184;
pub(super) const PORTAMENTO: usize = 185;
pub(super) const UNISON: usize = 186;
pub(super) const UNISON_DETUNE: usize = 187;
pub(super) const ANALOG_FEEL: usize = 188;
pub(super) const LEVEL: usize = 189;
pub(super) const MACRO: usize = 190;
/// First parameter of the matrix; each slot has source, target, destination
/// and amount.
pub(super) const MOD: usize = 194;
pub(super) const MOD_STRIDE: usize = 4;
pub(super) const MOD_SOURCE: usize = 0;
pub(super) const MOD_TARGET: usize = 1;
pub(super) const MOD_DEST: usize = 2;
pub(super) const MOD_AMOUNT: usize = 3;
pub(super) const FX_TYPE: usize = 226;
pub(super) const FX_RATE: usize = 227;
pub(super) const FX_DEPTH: usize = 228;
pub(super) const FX_FEEDBACK: usize = 229;
pub(super) const FX_TONE: usize = 230;
pub(super) const FX_TIME: usize = 231;
pub(super) const FX_MIX: usize = 232;
pub(super) const CHORUS_SEND: usize = 233;
pub(super) const CHORUS_RATE: usize = 234;
pub(super) const CHORUS_DEPTH: usize = 235;
pub(super) const REVERB_SEND: usize = 236;
pub(super) const REVERB_SIZE: usize = 237;
pub(super) const REVERB_DECAY: usize = 238;

pub(super) const PARAM_COUNT: usize = 239;

macro_rules! lfo {
    ($p:literal, $l:literal) => {
        [
            Param(
                concat!("P", $p, " LFO ", $l, " Shape"),
                0.0,
                4.0,
                0.0,
                Choice(&LFO_SHAPE_LABELS),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Rate"),
                0.02,
                20.0,
                4.0,
                Log(Hertz),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Sync"),
                0.0,
                12.0,
                0.0,
                Choice(&NOTE_LABELS),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Fade"),
                0.0,
                5_000.0,
                0.0,
                Linear(Milliseconds),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Pitch"),
                -LFO_PITCH_RANGE,
                LFO_PITCH_RANGE,
                0.0,
                Linear(Semitones),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Filter"),
                -1.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Amp"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " LFO ", $l, " Pan"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
        ]
    };
}

macro_rules! partial {
    ($p:literal, $on:expr) => {{
        let [s1, r1, y1, f1, p1, c1, a1, n1] = lfo!($p, "1");
        let [s2, r2, y2, f2, p2, c2, a2, n2] = lfo!($p, "2");
        [
            Param(concat!("P", $p, " On"), 0.0, 1.0, $on, Toggle),
            Param(
                concat!("P", $p, " Wave"),
                0.0,
                14.0,
                0.0,
                Choice(&WAVE_LABELS),
            ),
            Param(
                concat!("P", $p, " Wave Mod"),
                0.0,
                1.0,
                0.4,
                Linear(Percent),
            ),
            Param(concat!("P", $p, " Level"), 0.0, 1.0, 0.8, Linear(Percent)),
            Param(concat!("P", $p, " Pan"), -1.0, 1.0, 0.0, Linear(Percent)),
            Param(
                concat!("P", $p, " Coarse"),
                -48.0,
                48.0,
                0.0,
                Steps(Semitones),
            ),
            Param(
                concat!("P", $p, " Fine (cents)"),
                -100.0,
                100.0,
                0.0,
                Linear(Unitless),
            ),
            Param(
                concat!("P", $p, " Key Low"),
                0.0,
                127.0,
                0.0,
                Steps(Unitless),
            ),
            Param(
                concat!("P", $p, " Key High"),
                0.0,
                127.0,
                127.0,
                Steps(Unitless),
            ),
            Param(
                concat!("P", $p, " Vel Low"),
                1.0,
                127.0,
                1.0,
                Steps(Unitless),
            ),
            Param(
                concat!("P", $p, " Vel High"),
                1.0,
                127.0,
                127.0,
                Steps(Unitless),
            ),
            Param(
                concat!("P", $p, " Vel Sens"),
                0.0,
                1.0,
                0.5,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Pitch Depth"),
                -PITCH_ENV_RANGE,
                PITCH_ENV_RANGE,
                0.0,
                Linear(Semitones),
            ),
            Param(
                concat!("P", $p, " Pitch Attack"),
                0.5,
                5_000.0,
                0.5,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Pitch Decay"),
                1.0,
                5_000.0,
                80.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Pitch Release"),
                1.0,
                5_000.0,
                100.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Filter Type"),
                0.0,
                5.0,
                1.0,
                Choice(&FILTER_LABELS),
            ),
            Param(
                concat!("P", $p, " Cutoff"),
                20.0,
                20_000.0,
                8_000.0,
                Log(Hertz),
            ),
            Param(
                concat!("P", $p, " Resonance"),
                0.0,
                1.0,
                0.15,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Key Follow"),
                0.0,
                1.0,
                0.5,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Filter Env"),
                -1.0,
                1.0,
                0.3,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Filter Attack"),
                0.5,
                10_000.0,
                2.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Filter Decay"),
                1.0,
                10_000.0,
                400.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Filter Sustain"),
                0.0,
                1.0,
                0.4,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Filter Release"),
                1.0,
                10_000.0,
                300.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Amp Attack"),
                0.5,
                10_000.0,
                2.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Amp Decay"),
                1.0,
                10_000.0,
                600.0,
                Log(Milliseconds),
            ),
            Param(
                concat!("P", $p, " Amp Sustain"),
                0.0,
                1.0,
                0.8,
                Linear(Percent),
            ),
            Param(
                concat!("P", $p, " Amp Release"),
                1.0,
                10_000.0,
                250.0,
                Log(Milliseconds),
            ),
            s1,
            r1,
            y1,
            f1,
            p1,
            c1,
            a1,
            n1,
            s2,
            r2,
            y2,
            f2,
            p2,
            c2,
            a2,
            n2,
        ]
    }};
}

macro_rules! mod_slot {
    ($n:literal) => {
        [
            Param(
                concat!("Mod ", $n, " Source"),
                0.0,
                6.0,
                0.0,
                Choice(&MOD_SOURCE_LABELS),
            ),
            Param(
                concat!("Mod ", $n, " Target"),
                0.0,
                4.0,
                0.0,
                Choice(&MOD_TARGET_LABELS),
            ),
            Param(
                concat!("Mod ", $n, " Destination"),
                0.0,
                6.0,
                0.0,
                Choice(&MOD_DEST_LABELS),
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

const PARTIAL_SPECS: [[Param; PARTIAL_STRIDE]; PARTIALS] = [
    partial!("1", 1.0),
    partial!("2", 0.0),
    partial!("3", 0.0),
    partial!("4", 0.0),
];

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

const COMMON_SPECS: [Param; MOD - STRUCTURE[0]] = [
    Param("Structure 1-2", 0.0, 3.0, 0.0, Choice(&STRUCTURE_LABELS)),
    Param("Structure 1-2 Amount", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Structure 3-4", 0.0, 3.0, 0.0, Choice(&STRUCTURE_LABELS)),
    Param("Structure 3-4 Amount", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Voice Mode", 0.0, 2.0, 0.0, Choice(&VOICE_MODE_LABELS)),
    Param("Portamento", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Unison", 1.0, MAX_UNISON as f64, 1.0, Steps(Unitless)),
    Param("Unison Detune (cents)", 0.0, 100.0, 15.0, Linear(Unitless)),
    Param("Analog Feel", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Macro 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 4", 0.0, 1.0, 0.0, Linear(Percent)),
];

const FX_SPECS: [Param; PARAM_COUNT - FX_TYPE] = [
    Param("FX Type", 0.0, 9.0, 0.0, Choice(&FX_LABELS)),
    Param("FX Rate", 0.05, 10.0, 0.8, Log(Hertz)),
    Param("FX Depth", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("FX Feedback", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("FX Tone", 200.0, 20_000.0, 8_000.0, Log(Hertz)),
    Param("FX Time", 10.0, 2_000.0, 350.0, Log(Milliseconds)),
    Param("FX Mix", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Chorus Send", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Chorus Rate", 0.05, 10.0, 0.6, Log(Hertz)),
    Param("Chorus Depth", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Reverb Send", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Reverb Size", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Reverb Decay", 100.0, 20_000.0, 2_500.0, Log(Milliseconds)),
];

/// Every parameter, in id order.
pub(super) const SPECS: [Param; PARAM_COUNT] = {
    let placeholder = Param("", 0.0, 0.0, 0.0, Toggle);
    let mut specs = [placeholder; PARAM_COUNT];
    let mut index = 0;
    while index < PARAM_COUNT {
        specs[index] = if index < STRUCTURE[0] {
            PARTIAL_SPECS[index / PARTIAL_STRIDE][index % PARTIAL_STRIDE]
        } else if index < MOD {
            COMMON_SPECS[index - STRUCTURE[0]]
        } else if index < FX_TYPE {
            MOD_SPECS[(index - MOD) / MOD_STRIDE][(index - MOD) % MOD_STRIDE]
        } else {
            FX_SPECS[index - FX_TYPE]
        };
        index += 1;
    }
    specs
};
