//! Stack parameters. A parameter's id is its index in `SPECS` and is saved in
//! projects and presets, so groups are only ever appended. Names carry a
//! group prefix ("Osc 2", "Filter 1", "Env 3", "Arp", "Reverb") because the
//! generic editor lays knobs out in this order with no other grouping.

use super::super::instrument::{Param, Scale};
use super::config::*;
use crate::ParamUnit::{Decibels, Hertz, Milliseconds, None, Percent, Semitones};
use Scale::{Choice, Linear, Log, Steps, Toggle};

/// Parameters per oscillator, from `OSC`.
pub(super) const OSC_LEN: usize = 11;
pub(super) const OSC_ON: usize = 0;
pub(super) const OSC_WAVE: usize = 1;
pub(super) const OSC_OCTAVE: usize = 2;
pub(super) const OSC_SEMITONE: usize = 3;
pub(super) const OSC_FINE: usize = 4;
pub(super) const OSC_LEVEL: usize = 5;
pub(super) const OSC_PAN: usize = 6;
pub(super) const OSC_HYPER_VOICES: usize = 7;
pub(super) const OSC_HYPER_DETUNE: usize = 8;
pub(super) const OSC_HYPER_DENSITY: usize = 9;
pub(super) const OSC_HYPER_SPREAD: usize = 10;

/// Parameters per filter, from `FILTER`.
pub(super) const FILTER_LEN: usize = 6;
pub(super) const FILTER_TYPE: usize = 0;
pub(super) const FILTER_CUTOFF: usize = 1;
pub(super) const FILTER_RESONANCE: usize = 2;
pub(super) const FILTER_DRIVE: usize = 3;
pub(super) const FILTER_KEY_TRACK: usize = 4;
pub(super) const FILTER_ENV_AMOUNT: usize = 5;

/// Parameters per envelope, from `ENV`.
pub(super) const ENV_LEN: usize = 5;

/// Parameters per LFO, from `LFO`.
pub(super) const LFO_LEN: usize = 4;
pub(super) const LFO_WAVE: usize = 0;
pub(super) const LFO_RATE: usize = 1;
pub(super) const LFO_SYNC_CHOICE: usize = 2;
pub(super) const LFO_PHASE: usize = 3;

/// Parameters per modulation slot, from `MOD`.
pub(super) const MOD_LEN: usize = 3;
pub(super) const MOD_SOURCE: usize = 0;
pub(super) const MOD_DESTINATION: usize = 1;
pub(super) const MOD_AMOUNT: usize = 2;

pub(super) const OSC: usize = 0;
/// Mode and amount of each oscillator pair (1 into 2, 3 into 4).
pub(super) const PAIR: usize = OSC + OSCILLATORS * OSC_LEN;
pub(super) const FILTER: usize = PAIR + 4;
pub(super) const ROUTING: usize = FILTER + FILTERS * FILTER_LEN;
pub(super) const ENV: usize = ROUTING + 1;
pub(super) const LFO: usize = ENV + ENVELOPES * ENV_LEN;
pub(super) const MOD: usize = LFO + LFOS * LFO_LEN;
pub(super) const ARP: usize = MOD + MOD_SLOTS * MOD_LEN;
pub(super) const ARP_ON: usize = ARP;
pub(super) const ARP_MODE: usize = ARP + 1;
pub(super) const ARP_RATE: usize = ARP + 2;
pub(super) const ARP_OCTAVES: usize = ARP + 3;
pub(super) const ARP_GATE: usize = ARP + 4;
pub(super) const ARP_SWING: usize = ARP + 5;
pub(super) const VOICE: usize = ARP + 6;
pub(super) const VOICE_MODE: usize = VOICE;
pub(super) const GLIDE: usize = VOICE + 1;
pub(super) const UNISON: usize = VOICE + 2;
pub(super) const UNISON_DETUNE: usize = VOICE + 3;
pub(super) const UNISON_WIDTH: usize = VOICE + 4;
pub(super) const VELOCITY: usize = VOICE + 5;
pub(super) const LEVEL: usize = VOICE + 6;
pub(super) const CHORUS: usize = VOICE + 7;
pub(super) const PHASER: usize = CHORUS + 4;
pub(super) const DELAY: usize = PHASER + 5;
pub(super) const EQ: usize = DELAY + 6;
pub(super) const REVERB: usize = EQ + 5;
/// Supersaw depth, appended after the effects so older ids keep their place.
pub(super) const HYPER_CURVE: usize = REVERB + 5;
pub(super) const UNISON_MIX: usize = HYPER_CURVE + 1;
pub(super) const UNISON_DRIFT: usize = HYPER_CURVE + 2;
pub(super) const RANDOM_PHASE: usize = HYPER_CURVE + 3;
pub(super) const COUNT: usize = HYPER_CURVE + 4;

macro_rules! osc {
    ($n:literal, $on:expr, $wave:expr, $octave:expr, $level:expr, $pan:expr) => {
        [
            Param(concat!("Osc ", $n, " On"), 0.0, 1.0, $on, Toggle),
            Param(concat!("Osc ", $n, " Wave"), 0.0, 5.0, $wave, Choice(WAVES)),
            Param(
                concat!("Osc ", $n, " Octave"),
                -3.0,
                3.0,
                $octave,
                Steps(None),
            ),
            Param(
                concat!("Osc ", $n, " Semitone"),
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
                Linear(None),
            ),
            Param(
                concat!("Osc ", $n, " Level"),
                0.0,
                1.0,
                $level,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Pan"),
                -1.0,
                1.0,
                $pan,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Hyper Voices"),
                1.0,
                9.0,
                7.0,
                Steps(None),
            ),
            Param(
                concat!("Osc ", $n, " Hyper Detune"),
                0.0,
                1.0,
                0.35,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Hyper Density"),
                0.0,
                1.0,
                0.7,
                Linear(Percent),
            ),
            Param(
                concat!("Osc ", $n, " Hyper Spread"),
                0.0,
                1.0,
                0.6,
                Linear(Percent),
            ),
        ]
    };
}

macro_rules! filter {
    ($n:literal, $kind:expr, $cutoff:expr, $amount:expr) => {
        [
            Param(
                concat!("Filter ", $n, " Type"),
                0.0,
                5.0,
                $kind,
                Choice(FILTER_TYPES),
            ),
            Param(
                concat!("Filter ", $n, " Cutoff"),
                20.0,
                20_000.0,
                $cutoff,
                Log(Hertz),
            ),
            Param(
                concat!("Filter ", $n, " Resonance"),
                0.0,
                1.0,
                0.2,
                Linear(Percent),
            ),
            Param(
                concat!("Filter ", $n, " Drive"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
            Param(
                concat!("Filter ", $n, " Key Track"),
                0.0,
                1.0,
                0.4,
                Linear(Percent),
            ),
            Param(
                concat!("Filter ", $n, " Env Amount"),
                -72.0,
                72.0,
                $amount,
                Linear(Semitones),
            ),
        ]
    };
}

macro_rules! env {
    ($n:literal, $attack:expr, $decay:expr, $sustain:expr, $release:expr) => {
        [
            Param(
                concat!("Env ", $n, " Attack"),
                0.5,
                10_000.0,
                $attack,
                Log(Milliseconds),
            ),
            Param(
                concat!("Env ", $n, " Decay"),
                1.0,
                10_000.0,
                $decay,
                Log(Milliseconds),
            ),
            Param(
                concat!("Env ", $n, " Sustain"),
                0.0,
                1.0,
                $sustain,
                Linear(Percent),
            ),
            Param(
                concat!("Env ", $n, " Release"),
                1.0,
                15_000.0,
                $release,
                Log(Milliseconds),
            ),
            Param(
                concat!("Env ", $n, " Curve"),
                -1.0,
                1.0,
                0.4,
                Linear(Percent),
            ),
        ]
    };
}

macro_rules! lfo {
    ($n:literal, $wave:expr, $rate:expr) => {
        [
            Param(
                concat!("LFO ", $n, " Wave"),
                0.0,
                5.0,
                $wave,
                Choice(LFO_WAVES),
            ),
            Param(concat!("LFO ", $n, " Rate"), 0.02, 30.0, $rate, Log(Hertz)),
            Param(
                concat!("LFO ", $n, " Sync"),
                0.0,
                11.0,
                0.0,
                Choice(LFO_SYNC),
            ),
            Param(
                concat!("LFO ", $n, " Phase"),
                0.0,
                1.0,
                0.0,
                Linear(Percent),
            ),
        ]
    };
}

macro_rules! slot {
    ($n:literal) => {
        [
            Param(
                concat!("Mod ", $n, " Source"),
                0.0,
                9.0,
                0.0,
                Choice(MOD_SOURCES),
            ),
            Param(
                concat!("Mod ", $n, " Destination"),
                0.0,
                18.0,
                0.0,
                Choice(MOD_DESTINATIONS),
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

const OSCS: [&[Param]; OSCILLATORS] = [
    &osc!("1", 1.0, 5.0, 0.0, 0.7, 0.0),
    &osc!("2", 1.0, 2.0, -1.0, 0.3, 0.0),
    &osc!("3", 0.0, 3.0, 0.0, 0.3, 0.0),
    &osc!("4", 0.0, 0.0, -1.0, 0.4, 0.0),
];

const PAIRS: [Param; 4] = [
    Param("Osc 1>2 Mode", 0.0, 3.0, 0.0, Choice(PAIR_MODES)),
    Param("Osc 1>2 Amount", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Osc 3>4 Mode", 0.0, 3.0, 0.0, Choice(PAIR_MODES)),
    Param("Osc 3>4 Amount", 0.0, 1.0, 0.3, Linear(Percent)),
];

const FILTER_1: [Param; FILTER_LEN] = filter!("1", 1.0, 3_500.0, 18.0);
const FILTER_2: [Param; FILTER_LEN] = filter!("2", 0.0, 8_000.0, 0.0);
const ROUTE: [Param; 1] = [Param("Filter Routing", 0.0, 1.0, 0.0, Choice(ROUTINGS))];

const ENVS: [&[Param]; ENVELOPES] = [
    &env!("1", 3.0, 400.0, 0.75, 300.0),
    &env!("2", 2.0, 500.0, 0.3, 300.0),
    &env!("3", 200.0, 800.0, 0.5, 500.0),
    &env!("4", 1.0, 150.0, 0.0, 150.0),
];

const LFO_GROUPS: [&[Param]; LFOS] = [&lfo!("1", 0.0, 5.0), &lfo!("2", 1.0, 0.3)];

const SLOTS: [&[Param]; MOD_SLOTS] = [
    &slot!("1"),
    &slot!("2"),
    &slot!("3"),
    &slot!("4"),
    &slot!("5"),
    &slot!("6"),
    &slot!("7"),
    &slot!("8"),
];

const ARPEGGIATOR: [Param; 6] = [
    Param("Arp On", 0.0, 1.0, 0.0, Toggle),
    Param("Arp Mode", 0.0, 4.0, 0.0, Choice(ARP_MODES)),
    Param("Arp Rate", 0.0, 5.0, 3.0, Choice(ARP_RATES)),
    Param("Arp Octaves", 1.0, 4.0, 1.0, Steps(None)),
    Param("Arp Gate", 0.05, 1.0, 0.5, Linear(Percent)),
    Param("Arp Swing", 0.0, 1.0, 0.0, Linear(Percent)),
];

const VOICING: [Param; 7] = [
    Param("Voice Mode", 0.0, 2.0, 0.0, Choice(VOICE_MODES)),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Unison Voices", 1.0, MAX_UNISON as f64, 1.0, Steps(None)),
    Param("Unison Detune (cents)", 0.0, 50.0, 12.0, Linear(None)),
    Param("Unison Width", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Velocity Sensitivity", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
];

const CHORUS_FX: [Param; 4] = [
    Param("Chorus On", 0.0, 1.0, 0.0, Toggle),
    Param("Chorus Rate", 0.05, 10.0, 0.8, Log(Hertz)),
    Param("Chorus Depth", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Chorus Mix", 0.0, 1.0, 0.4, Linear(Percent)),
];

const PHASER_FX: [Param; 5] = [
    Param("Phaser On", 0.0, 1.0, 0.0, Toggle),
    Param("Phaser Rate", 0.02, 10.0, 0.4, Log(Hertz)),
    Param("Phaser Depth", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Phaser Feedback", -0.9, 0.9, 0.4, Linear(Percent)),
    Param("Phaser Mix", 0.0, 1.0, 0.5, Linear(Percent)),
];

const DELAY_FX: [Param; 6] = [
    Param("Delay On", 0.0, 1.0, 0.0, Toggle),
    Param("Delay Sync", 0.0, 9.0, 4.0, Choice(DELAY_SYNC)),
    Param("Delay Time", 1.0, 2_000.0, 300.0, Log(Milliseconds)),
    Param("Delay Feedback", 0.0, 0.95, 0.35, Linear(Percent)),
    Param("Delay Ping-Pong", 0.0, 1.0, 1.0, Toggle),
    Param("Delay Mix", 0.0, 1.0, 0.25, Linear(Percent)),
];

const EQ_FX: [Param; 5] = [
    Param("EQ On", 0.0, 1.0, 0.0, Toggle),
    Param("EQ Low", -18.0, 18.0, 0.0, Linear(Decibels)),
    Param("EQ Mid", -18.0, 18.0, 0.0, Linear(Decibels)),
    Param("EQ Mid Freq", 20.0, 20_000.0, 1_500.0, Log(Hertz)),
    Param("EQ High", -18.0, 18.0, 0.0, Linear(Decibels)),
];

const REVERB_FX: [Param; 5] = [
    Param("Reverb On", 0.0, 1.0, 0.0, Toggle),
    Param("Reverb Size", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Reverb Decay", 100.0, 20_000.0, 3_000.0, Log(Milliseconds)),
    Param("Reverb Damping", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Reverb Mix", 0.0, 1.0, 0.25, Linear(Percent)),
];

const SUPERSAW: [Param; 4] = [
    Param("Hyper Curve", 0.0, 1.0, 0.0, Choice(HYPER_CURVES)),
    Param("Unison Mix", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Unison Drift", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Random Phase", 0.0, 1.0, 0.0, Toggle),
];

const GROUPS: [&[Param]; 23] = [
    OSCS[0],
    OSCS[1],
    OSCS[2],
    OSCS[3],
    &PAIRS,
    &FILTER_1,
    &FILTER_2,
    &ROUTE,
    ENVS[0],
    ENVS[1],
    ENVS[2],
    ENVS[3],
    LFO_GROUPS[0],
    LFO_GROUPS[1],
    &SLOTS_FLAT,
    &ARPEGGIATOR,
    &VOICING,
    &CHORUS_FX,
    &PHASER_FX,
    &DELAY_FX,
    &EQ_FX,
    &REVERB_FX,
    &SUPERSAW,
];

const SLOTS_FLAT: [Param; MOD_SLOTS * MOD_LEN] = join(&SLOTS);

/// Every parameter, in id order.
pub(super) const SPECS: [Param; COUNT] = join(&GROUPS);

/// Concatenates parameter groups into one array of exactly `N`.
const fn join<const N: usize>(groups: &[&[Param]]) -> [Param; N] {
    let mut out = [Param("", 0.0, 0.0, 0.0, Toggle); N];
    let mut written = 0;
    let mut group = 0;
    while group < groups.len() {
        let mut index = 0;
        while index < groups[group].len() {
            out[written] = groups[group][index];
            written += 1;
            index += 1;
        }
        group += 1;
    }
    assert!(written == N, "parameter groups do not fill the table");
    out
}
