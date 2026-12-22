//! Prism parameter list. The index of an entry is its saved id: append only,
//! never reorder.

use super::config::*;
use crate::ParamId;
use crate::ParamUnit::{Decibels, Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::{PITCH_ENV_SPECS, Param, Scale};
use crate::builtin::wavetable_file::IMPORTED;
use Scale::{Choice, Linear, Log, Steps, Toggle};

/// Offsets inside one oscillator's block.
pub(super) const OSC_ON: usize = 0;
pub(super) const OSC_TABLE: usize = 1;
pub(super) const OSC_POSITION: usize = 2;
pub(super) const OSC_WARP_MODE: usize = 3;
pub(super) const OSC_WARP: usize = 4;
pub(super) const OSC_OCTAVE: usize = 5;
pub(super) const OSC_SEMI: usize = 6;
pub(super) const OSC_FINE: usize = 7;
pub(super) const OSC_LEVEL: usize = 8;
pub(super) const OSC_PAN: usize = 9;
pub(super) const OSC_UNISON: usize = 10;
pub(super) const OSC_DETUNE: usize = 11;
pub(super) const OSC_BLEND: usize = 12;
pub(super) const OSC_SPREAD: usize = 13;
pub(super) const OSC_PHASE: usize = 14;
pub(super) const OSC_RANDOM: usize = 15;
const OSC_STRIDE: usize = 16;
/// First parameter of each oscillator. C's block was appended, so it sits
/// after the original list.
pub(super) const OSC: [usize; OSCILLATORS] = [0, OSC_STRIDE, OSC_C];
/// The tables of A and B, and the value that plays the imported file.
pub(in crate::builtin) const FILE_PARAMS: ([ParamId; IMPORTED], f64) = (
    [
        ParamId((OSC[0] + OSC_TABLE) as u32),
        ParamId((OSC[1] + OSC_TABLE) as u32),
    ],
    USER_TABLE as f64,
);
const OSC_C: usize = 143;

pub(super) const SUB_ON: usize = 32;
pub(super) const SUB_SHAPE: usize = 33;
pub(super) const SUB_OCTAVE: usize = 34;
pub(super) const SUB_LEVEL: usize = 35;
pub(super) const NOISE_ON: usize = 36;
pub(super) const NOISE_COLOR: usize = 37;
pub(super) const NOISE_LEVEL: usize = 38;

/// Offsets inside one filter's block.
pub(super) const FILTER_ON: usize = 0;
pub(super) const FILTER_TYPE: usize = 1;
pub(super) const FILTER_CUTOFF: usize = 2;
pub(super) const FILTER_RESONANCE: usize = 3;
pub(super) const FILTER_DRIVE: usize = 4;
pub(super) const FILTER_KEY: usize = 5;
/// First parameter of each filter.
pub(super) const FILTER: [usize; FILTERS] = [39, 45];
pub(super) const ROUTING: usize = 51;

/// First parameter of each envelope: attack, decay, sustain, release.
pub(super) const ENV: [usize; ENVELOPES] = [52, 56, 60, 64];

/// Offsets inside one LFO's block.
pub(super) const LFO_SHAPE: usize = 0;
pub(super) const LFO_RATE: usize = 1;
pub(super) const LFO_SYNC: usize = 2;
pub(super) const LFO_DIVISION: usize = 3;
pub(super) const LFO_RETRIGGER: usize = 4;
/// First parameter of each LFO. LFOs 5 to 8 were appended.
pub(super) const LFO: [usize; LFOS] = [68, 73, 78, 83, 169, 174, 179, 184];
/// Offsets inside one LFO's appended block of extras.
pub(super) const LFO_MODE: usize = 0;
pub(super) const LFO_RISE: usize = 1;
pub(super) const LFO_DELAY: usize = 2;
pub(super) const LFO_SMOOTH: usize = 3;
pub(super) const LFO_PHASE: usize = 4;
const LFO_EXTRA_FIRST: usize = 189;
const LFO_EXTRA_STRIDE: usize = 5;
/// First extra of each LFO.
pub(super) const LFO_EXTRA: [usize; LFOS] = const_blocks::<LFOS>(LFO_EXTRA_FIRST, LFO_EXTRA_STRIDE);

/// Offsets inside one modulation row.
pub(super) const MOD_SOURCE: usize = 0;
pub(super) const MOD_DEST: usize = 1;
pub(super) const MOD_AMOUNT: usize = 2;
/// First parameter of each modulation row. Rows 9 to 16 were appended.
pub(super) const MOD: [usize; MOD_SLOTS] = [
    88, 91, 94, 97, 100, 103, 106, 109, 229, 232, 235, 238, 241, 244, 247, 250,
];
/// Offsets inside one modulation row's appended block of extras.
pub(super) const MOD_AUX: usize = 0;
pub(super) const MOD_CURVE: usize = 1;
pub(super) const MOD_BIPOLAR: usize = 2;
const MOD_EXTRA_FIRST: usize = 253;
const MOD_EXTRA_STRIDE: usize = 3;
/// First extra of each modulation row.
pub(super) const MOD_EXTRA: [usize; MOD_SLOTS] =
    const_blocks::<MOD_SLOTS>(MOD_EXTRA_FIRST, MOD_EXTRA_STRIDE);

pub(super) const VOICE_MODE: usize = 112;
pub(super) const GLIDE: usize = 113;
pub(super) const VOICE_LIMIT: usize = 114;
pub(super) const VELOCITY: usize = 115;

pub(super) const DIST_ON: usize = 116;
pub(super) const DIST_SHAPE: usize = 117;
pub(super) const DIST_DRIVE: usize = 118;
pub(super) const DIST_MIX: usize = 119;
pub(super) const CHORUS_ON: usize = 120;
pub(super) const CHORUS_RATE: usize = 121;
pub(super) const CHORUS_DEPTH: usize = 122;
pub(super) const CHORUS_MIX: usize = 123;
pub(super) const DELAY_ON: usize = 124;
pub(super) const DELAY_SYNC: usize = 125;
pub(super) const DELAY_TIME: usize = 126;
pub(super) const DELAY_FEEDBACK: usize = 127;
pub(super) const DELAY_MIX: usize = 128;
pub(super) const DELAY_PING_PONG: usize = 129;
pub(super) const REVERB_ON: usize = 130;
pub(super) const REVERB_SIZE: usize = 131;
pub(super) const REVERB_DECAY: usize = 132;
pub(super) const REVERB_DAMPING: usize = 133;
pub(super) const REVERB_MIX: usize = 134;
pub(super) const LEVEL: usize = 135;

/// Detune curve of each oscillator, appended after the original list.
pub(super) const DETUNE_CURVE: [usize; OSCILLATORS] = [136, 137, C_DETUNE_CURVE];
/// Amount, decay and curve of the pitch envelope.
pub(super) const PITCH_ENV: usize = 138;
/// Linear unison detune at full amount, in cents, of each oscillator.
pub(super) const DETUNE_RANGE: [usize; OSCILLATORS] = [141, 142, C_DETUNE_RANGE];

/// Oscillator C's detune curve and range sit after its block.
const C_DETUNE_CURVE: usize = 159;
const C_DETUNE_RANGE: usize = 160;
pub(super) const MACRO: usize = 161;
/// Hold of each envelope.
pub(super) const ENV_HOLD: [usize; ENVELOPES] = [301, 302, 303, 304];
/// Attack, decay and release curves of each envelope.
pub(super) const ENV_CURVE: [usize; ENVELOPES] = [305, 308, 311, 314];
/// Route of A, B, C, the sub and the noise, in `ROUTE_SOURCES` order.
pub(super) const ROUTE: usize = 317;
pub(super) const ROUTE_SOURCES: usize = 5;
pub(super) const ROUTE_SUB: usize = OSCILLATORS;
pub(super) const ROUTE_NOISE: usize = OSCILLATORS + 1;
pub(super) const SUB_PAN: usize = 322;
pub(super) const NOISE_PITCH: usize = 323;
pub(super) const NOISE_PAN: usize = 324;
pub(super) const NOISE_KEY: usize = 325;
/// Offsets inside one filter's appended block of extras.
pub(super) const FILTER_MIX: usize = 0;
pub(super) const FILTER_PAN: usize = 1;
pub(super) const FILTER_FAT: usize = 2;
/// First extra of each filter.
pub(super) const FILTER_EXTRA: [usize; FILTERS] = [326, 329];
pub(super) const LEGATO: usize = 332;
pub(super) const ALWAYS_GLIDE: usize = 333;
pub(super) const GLIDE_CURVE: usize = 334;
pub(super) const MASTER_TUNE: usize = 335;
pub(super) const HYPER_ON: usize = 336;
pub(super) const HYPER_RATE: usize = 337;
pub(super) const HYPER_DETUNE: usize = 338;
pub(super) const HYPER_UNISON: usize = 339;
pub(super) const HYPER_MIX: usize = 340;
pub(super) const FLANGER_ON: usize = 341;
pub(super) const FLANGER_RATE: usize = 342;
pub(super) const FLANGER_DEPTH: usize = 343;
pub(super) const FLANGER_FEEDBACK: usize = 344;
pub(super) const FLANGER_MIX: usize = 345;
pub(super) const PHASER_ON: usize = 346;
pub(super) const PHASER_RATE: usize = 347;
pub(super) const PHASER_DEPTH: usize = 348;
pub(super) const PHASER_FEEDBACK: usize = 349;
pub(super) const PHASER_MIX: usize = 350;
pub(super) const COMP_ON: usize = 351;
pub(super) const COMP_THRESHOLD: usize = 352;
pub(super) const COMP_RATIO: usize = 353;
pub(super) const COMP_ATTACK: usize = 354;
pub(super) const COMP_RELEASE: usize = 355;
pub(super) const COMP_GAIN: usize = 356;
pub(super) const EQ_ON: usize = 357;
pub(super) const EQ_LOW_FREQ: usize = 358;
pub(super) const EQ_LOW_GAIN: usize = 359;
pub(super) const EQ_HIGH_FREQ: usize = 360;
pub(super) const EQ_HIGH_GAIN: usize = 361;
pub(super) const FX_FILTER_ON: usize = 362;
pub(super) const FX_FILTER_TYPE: usize = 363;
pub(super) const FX_FILTER_CUTOFF: usize = 364;
pub(super) const FX_FILTER_RESONANCE: usize = 365;
pub(super) const FX_FILTER_MIX: usize = 366;
pub(super) const DIST_MODE: usize = 367;
pub(super) const MOD_WHEEL: usize = 368;
pub(super) const AFTERTOUCH: usize = 369;
/// The parameter each effect destination moves, in `DEST_FX` order.
pub(super) const FX_DEST_PARAMS: [usize; FX_DESTS] = [
    DIST_DRIVE,
    DIST_MIX,
    CHORUS_MIX,
    DELAY_MIX,
    REVERB_MIX,
    HYPER_MIX,
    FLANGER_MIX,
    PHASER_MIX,
    FX_FILTER_CUTOFF,
    FX_FILTER_MIX,
];

pub(super) const PARAM_COUNT: usize = 370;

/// `N` evenly spaced block starts.
const fn const_blocks<const N: usize>(first: usize, stride: usize) -> [usize; N] {
    let mut blocks = [0; N];
    let mut index = 0;
    while index < N {
        blocks[index] = first + index * stride;
        index += 1;
    }
    blocks
}

pub(super) static SPECS: [Param; PARAM_COUNT] = [
    // Oscillator A.
    Param("A On", 0.0, 1.0, 1.0, Toggle),
    Param(
        "A Table",
        0.0,
        (TABLE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&TABLE_LABELS),
    ),
    Param("A Position", 0.0, 1.0, 0.66, Linear(Percent)),
    Param(
        "A Warp Mode",
        0.0,
        (WARP_LABELS.len() - 1) as f64,
        0.0,
        Choice(&WARP_LABELS),
    ),
    Param("A Warp", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("A Octave", -4.0, 4.0, 0.0, Steps(Unitless)),
    Param("A Semi", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("A Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("A Level", 0.0, 1.0, 0.8, Linear(Percent)),
    Param("A Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("A Unison", 1.0, 16.0, 1.0, Steps(Unitless)),
    Param("A Detune", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("A Blend", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("A Spread", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("A Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("A Random Phase", 0.0, 1.0, 1.0, Linear(Percent)),
    // Oscillator B.
    Param("B On", 0.0, 1.0, 0.0, Toggle),
    Param(
        "B Table",
        0.0,
        (TABLE_LABELS.len() - 1) as f64,
        1.0,
        Choice(&TABLE_LABELS),
    ),
    Param("B Position", 0.0, 1.0, 0.3, Linear(Percent)),
    Param(
        "B Warp Mode",
        0.0,
        (WARP_LABELS.len() - 1) as f64,
        0.0,
        Choice(&WARP_LABELS),
    ),
    Param("B Warp", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("B Octave", -4.0, 4.0, 0.0, Steps(Unitless)),
    Param("B Semi", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("B Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("B Level", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("B Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("B Unison", 1.0, 16.0, 1.0, Steps(Unitless)),
    Param("B Detune", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("B Blend", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("B Spread", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("B Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("B Random Phase", 0.0, 1.0, 1.0, Linear(Percent)),
    // Sub and noise.
    Param("Sub On", 0.0, 1.0, 0.0, Toggle),
    Param("Sub Shape", 0.0, 3.0, 0.0, Choice(&SUB_SHAPE_LABELS)),
    Param("Sub Octave", 0.0, 2.0, 1.0, Choice(&SUB_OCTAVE_LABELS)),
    Param("Sub Level", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Noise On", 0.0, 1.0, 0.0, Toggle),
    Param("Noise Color", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Noise Level", 0.0, 1.0, 0.2, Linear(Percent)),
    // Filter 1.
    Param("F1 On", 0.0, 1.0, 1.0, Toggle),
    Param(
        "F1 Type",
        0.0,
        (FILTER_TYPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&FILTER_TYPE_LABELS),
    ),
    Param("F1 Cutoff", 20.0, 20_000.0, 6_000.0, Log(Hertz)),
    Param("F1 Resonance", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("F1 Drive", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("F1 Key Track", 0.0, 1.0, 0.4, Linear(Percent)),
    // Filter 2.
    Param("F2 On", 0.0, 1.0, 0.0, Toggle),
    Param(
        "F2 Type",
        0.0,
        (FILTER_TYPE_LABELS.len() - 1) as f64,
        1.0,
        Choice(&FILTER_TYPE_LABELS),
    ),
    Param("F2 Cutoff", 20.0, 20_000.0, 80.0, Log(Hertz)),
    Param("F2 Resonance", 0.0, 1.0, 0.1, Linear(Percent)),
    Param("F2 Drive", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("F2 Key Track", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Filter Routing", 0.0, 1.0, 0.0, Choice(&ROUTING_LABELS)),
    // Envelopes: 1 is the amplitude.
    Param("Amp Attack", 0.5, 10_000.0, 4.0, Log(Milliseconds)),
    Param("Amp Decay", 1.0, 10_000.0, 400.0, Log(Milliseconds)),
    Param("Amp Sustain", 0.0, 1.0, 0.8, Linear(Percent)),
    Param("Amp Release", 1.0, 10_000.0, 250.0, Log(Milliseconds)),
    Param("Env 2 Attack", 0.5, 10_000.0, 5.0, Log(Milliseconds)),
    Param("Env 2 Decay", 1.0, 10_000.0, 450.0, Log(Milliseconds)),
    Param("Env 2 Sustain", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("Env 2 Release", 1.0, 10_000.0, 300.0, Log(Milliseconds)),
    Param("Env 3 Attack", 0.5, 10_000.0, 800.0, Log(Milliseconds)),
    Param("Env 3 Decay", 1.0, 10_000.0, 1_500.0, Log(Milliseconds)),
    Param("Env 3 Sustain", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Env 3 Release", 1.0, 10_000.0, 800.0, Log(Milliseconds)),
    Param("Env 4 Attack", 0.5, 10_000.0, 1.0, Log(Milliseconds)),
    Param("Env 4 Decay", 1.0, 10_000.0, 120.0, Log(Milliseconds)),
    Param("Env 4 Sustain", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 4 Release", 1.0, 10_000.0, 120.0, Log(Milliseconds)),
    // LFOs.
    Param("LFO 1 Shape", 0.0, 13.0, 0.0, Choice(&LFO_SHAPE_LABELS)),
    Param("LFO 1 Rate", 0.01, 40.0, 2.0, Log(Hertz)),
    Param("LFO 1 Sync", 0.0, 1.0, 0.0, Toggle),
    Param("LFO 1 Division", 0.0, 20.0, 6.0, Choice(&DIVISION_LABELS)),
    Param("LFO 1 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param("LFO 2 Shape", 0.0, 13.0, 1.0, Choice(&LFO_SHAPE_LABELS)),
    Param("LFO 2 Rate", 0.01, 40.0, 0.5, Log(Hertz)),
    Param("LFO 2 Sync", 0.0, 1.0, 0.0, Toggle),
    Param("LFO 2 Division", 0.0, 20.0, 9.0, Choice(&DIVISION_LABELS)),
    Param("LFO 2 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param("LFO 3 Shape", 0.0, 13.0, 2.0, Choice(&LFO_SHAPE_LABELS)),
    Param("LFO 3 Rate", 0.01, 40.0, 4.0, Log(Hertz)),
    Param("LFO 3 Sync", 0.0, 1.0, 1.0, Toggle),
    Param("LFO 3 Division", 0.0, 20.0, 3.0, Choice(&DIVISION_LABELS)),
    Param("LFO 3 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param("LFO 4 Shape", 0.0, 13.0, 5.0, Choice(&LFO_SHAPE_LABELS)),
    Param("LFO 4 Rate", 0.01, 40.0, 6.0, Log(Hertz)),
    Param("LFO 4 Sync", 0.0, 1.0, 1.0, Toggle),
    Param("LFO 4 Division", 0.0, 20.0, 1.0, Choice(&DIVISION_LABELS)),
    Param("LFO 4 Retrigger", 0.0, 1.0, 1.0, Toggle),
    // Modulation matrix.
    Param(
        "Mod 1 Source",
        0.0,
        (SOURCES - 1) as f64,
        1.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 1 Destination",
        0.0,
        (DESTS - 1) as f64,
        11.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 1 Amount", -1.0, 1.0, 0.25, Linear(Percent)),
    Param(
        "Mod 2 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 2 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 2 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 3 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 3 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 3 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 4 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 4 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 4 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 5 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 5 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 5 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 6 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 6 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 6 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 7 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 7 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 7 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 8 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 8 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 8 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    // Voicing.
    Param("Voice Mode", 0.0, 2.0, 0.0, Choice(&VOICE_MODE_LABELS)),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Polyphony", 1.0, 16.0, 16.0, Steps(Unitless)),
    Param("Velocity Sensitivity", 0.0, 1.0, 0.7, Linear(Percent)),
    // Effects.
    Param("Distortion On", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Distortion Shape",
        0.0,
        2.0,
        0.0,
        Choice(&DISTORTION_SHAPE_LABELS),
    ),
    Param("Distortion Drive", 0.0, 40.0, 12.0, Linear(Decibels)),
    Param("Distortion Mix", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Chorus On", 0.0, 1.0, 0.0, Toggle),
    Param("Chorus Rate", 0.05, 10.0, 0.8, Log(Hertz)),
    Param("Chorus Depth", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Chorus Mix", 0.0, 1.0, 0.4, Linear(Percent)),
    Param("Delay On", 0.0, 1.0, 0.0, Toggle),
    Param("Delay Sync", 0.0, 9.0, 4.0, Choice(&DELAY_SYNC_LABELS)),
    Param("Delay Time", 1.0, 2_000.0, 300.0, Log(Milliseconds)),
    Param("Delay Feedback", 0.0, 0.95, 0.35, Linear(Percent)),
    Param("Delay Mix", 0.0, 1.0, 0.25, Linear(Percent)),
    Param("Delay Ping-pong", 0.0, 1.0, 1.0, Toggle),
    Param("Reverb On", 0.0, 1.0, 0.0, Toggle),
    Param("Reverb Size", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Reverb Decay", 100.0, 20_000.0, 2_500.0, Log(Milliseconds)),
    Param("Reverb Damping", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Reverb Mix", 0.0, 1.0, 0.25, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.7, Linear(Percent)),
    // Appended: detune curves, then the pitch envelope.
    Param(
        "A Detune Curve",
        0.0,
        2.0,
        0.0,
        Choice(&DETUNE_CURVE_LABELS),
    ),
    Param(
        "B Detune Curve",
        0.0,
        2.0,
        0.0,
        Choice(&DETUNE_CURVE_LABELS),
    ),
    PITCH_ENV_SPECS[0],
    PITCH_ENV_SPECS[1],
    PITCH_ENV_SPECS[2],
    // Appended: detune ranges.
    Param(
        "A Detune Range (cents)",
        0.0,
        MAX_DETUNE_RANGE,
        UNISON_MAX_CENTS,
        Linear(Unitless),
    ),
    Param(
        "B Detune Range (cents)",
        0.0,
        MAX_DETUNE_RANGE,
        UNISON_MAX_CENTS,
        Linear(Unitless),
    ),
    // Appended: oscillator C.
    Param("C On", 0.0, 1.0, 0.0, Toggle),
    Param(
        "C Table",
        0.0,
        (TABLE_LABELS.len() - 1) as f64,
        2.0,
        Choice(&TABLE_LABELS),
    ),
    Param("C Position", 0.0, 1.0, 0.5, Linear(Percent)),
    Param(
        "C Warp Mode",
        0.0,
        (WARP_LABELS.len() - 1) as f64,
        0.0,
        Choice(&WARP_LABELS),
    ),
    Param("C Warp", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("C Octave", -4.0, 4.0, 0.0, Steps(Unitless)),
    Param("C Semi", -12.0, 12.0, 0.0, Steps(Semitones)),
    Param("C Fine (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    Param("C Level", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("C Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("C Unison", 1.0, 16.0, 1.0, Steps(Unitless)),
    Param("C Detune", 0.0, 1.0, 0.2, Linear(Percent)),
    Param("C Blend", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("C Spread", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("C Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("C Random Phase", 0.0, 1.0, 1.0, Linear(Percent)),
    Param(
        "C Detune Curve",
        0.0,
        (DETUNE_CURVE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&DETUNE_CURVE_LABELS),
    ),
    Param(
        "C Detune Range (cents)",
        0.0,
        MAX_DETUNE_RANGE,
        UNISON_MAX_CENTS,
        Linear(Unitless),
    ),
    // Appended: macros.
    Param("Macro 1", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 2", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 3", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 4", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 5", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 6", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 7", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Macro 8", 0.0, 1.0, 0.0, Linear(Percent)),
    // Appended: LFOs 5 to 8.
    Param(
        "LFO 5 Shape",
        0.0,
        (LFO_SHAPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&LFO_SHAPE_LABELS),
    ),
    Param("LFO 5 Rate", 0.01, 40.0, 1.0, Log(Hertz)),
    Param("LFO 5 Sync", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 5 Division",
        0.0,
        (DIVISION_LABELS.len() - 1) as f64,
        6.0,
        Choice(&DIVISION_LABELS),
    ),
    Param("LFO 5 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 6 Shape",
        0.0,
        (LFO_SHAPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&LFO_SHAPE_LABELS),
    ),
    Param("LFO 6 Rate", 0.01, 40.0, 1.0, Log(Hertz)),
    Param("LFO 6 Sync", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 6 Division",
        0.0,
        (DIVISION_LABELS.len() - 1) as f64,
        6.0,
        Choice(&DIVISION_LABELS),
    ),
    Param("LFO 6 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 7 Shape",
        0.0,
        (LFO_SHAPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&LFO_SHAPE_LABELS),
    ),
    Param("LFO 7 Rate", 0.01, 40.0, 1.0, Log(Hertz)),
    Param("LFO 7 Sync", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 7 Division",
        0.0,
        (DIVISION_LABELS.len() - 1) as f64,
        6.0,
        Choice(&DIVISION_LABELS),
    ),
    Param("LFO 7 Retrigger", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 8 Shape",
        0.0,
        (LFO_SHAPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&LFO_SHAPE_LABELS),
    ),
    Param("LFO 8 Rate", 0.01, 40.0, 1.0, Log(Hertz)),
    Param("LFO 8 Sync", 0.0, 1.0, 0.0, Toggle),
    Param(
        "LFO 8 Division",
        0.0,
        (DIVISION_LABELS.len() - 1) as f64,
        6.0,
        Choice(&DIVISION_LABELS),
    ),
    Param("LFO 8 Retrigger", 0.0, 1.0, 0.0, Toggle),
    // Appended: LFO mode, rise, delay, smoothing and start phase.
    Param(
        "LFO 1 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 1 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 1 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 1 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 1 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 2 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 2 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 2 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 2 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 2 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 3 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 3 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 3 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 3 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 3 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 4 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 4 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 4 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 4 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 4 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 5 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 5 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 5 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 5 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 5 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 6 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 6 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 6 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 6 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 6 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 7 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 7 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 7 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 7 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 7 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "LFO 8 Mode",
        0.0,
        (LFO_MODE_LABELS.len() - 1) as f64,
        LFO_FREE as f64,
        Choice(&LFO_MODE_LABELS),
    ),
    Param(
        "LFO 8 Rise",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param(
        "LFO 8 Delay",
        0.0,
        LFO_MAX_TIME_MS,
        0.0,
        Linear(Milliseconds),
    ),
    Param("LFO 8 Smooth", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("LFO 8 Phase", 0.0, 1.0, 0.0, Linear(Percent)),
    // Appended: modulation rows 9 to 16.
    Param(
        "Mod 9 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 9 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 9 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 10 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 10 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 10 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 11 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 11 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 11 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 12 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 12 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 12 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 13 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 13 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 13 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 14 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 14 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 14 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 15 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 15 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 15 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param(
        "Mod 16 Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param(
        "Mod 16 Destination",
        0.0,
        (DESTS - 1) as f64,
        0.0,
        Choice(&DEST_LABELS),
    ),
    Param("Mod 16 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    // Appended: aux source, curve and polarity of every modulation row.
    Param(
        "Mod 1 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 1 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 1 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 2 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 2 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 2 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 3 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 3 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 3 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 4 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 4 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 4 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 5 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 5 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 5 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 6 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 6 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 6 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 7 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 7 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 7 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 8 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 8 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 8 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 9 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 9 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 9 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 10 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 10 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 10 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 11 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 11 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 11 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 12 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 12 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 12 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 13 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 13 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 13 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 14 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 14 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 14 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 15 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 15 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 15 Bipolar", 0.0, 1.0, 0.0, Toggle),
    Param(
        "Mod 16 Aux Source",
        0.0,
        (SOURCES - 1) as f64,
        0.0,
        Choice(&SOURCE_LABELS),
    ),
    Param("Mod 16 Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 16 Bipolar", 0.0, 1.0, 0.0, Toggle),
    // Appended: envelope holds and curves.
    Param("Amp Hold", 0.0, MAX_HOLD_MS, 0.0, Linear(Milliseconds)),
    Param("Env 2 Hold", 0.0, MAX_HOLD_MS, 0.0, Linear(Milliseconds)),
    Param("Env 3 Hold", 0.0, MAX_HOLD_MS, 0.0, Linear(Milliseconds)),
    Param("Env 4 Hold", 0.0, MAX_HOLD_MS, 0.0, Linear(Milliseconds)),
    Param("Amp Attack Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Amp Decay Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Amp Release Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 2 Attack Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 2 Decay Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 2 Release Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 3 Attack Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 3 Decay Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 3 Release Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 4 Attack Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 4 Decay Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Env 4 Release Curve", -1.0, 1.0, 0.0, Linear(Percent)),
    // Appended: where each source goes.
    Param(
        "A Route",
        0.0,
        (ROUTES - 1) as f64,
        ROUTE_BOTH as f64,
        Choice(&SOURCE_ROUTE_LABELS),
    ),
    Param(
        "B Route",
        0.0,
        (ROUTES - 1) as f64,
        ROUTE_BOTH as f64,
        Choice(&SOURCE_ROUTE_LABELS),
    ),
    Param(
        "C Route",
        0.0,
        (ROUTES - 1) as f64,
        ROUTE_BOTH as f64,
        Choice(&SOURCE_ROUTE_LABELS),
    ),
    Param(
        "Sub Route",
        0.0,
        (ROUTES - 1) as f64,
        ROUTE_BOTH as f64,
        Choice(&SOURCE_ROUTE_LABELS),
    ),
    Param(
        "Noise Route",
        0.0,
        (ROUTES - 1) as f64,
        ROUTE_BOTH as f64,
        Choice(&SOURCE_ROUTE_LABELS),
    ),
    // Appended: sub and noise placement.
    Param("Sub Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Noise Pitch", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("Noise Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Noise Key Track", 0.0, 1.0, 0.0, Linear(Percent)),
    // Appended: filter mix, pan and fat.
    Param("F1 Mix", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("F1 Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("F1 Fat", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("F2 Mix", 0.0, 1.0, 1.0, Linear(Percent)),
    Param("F2 Pan", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("F2 Fat", 0.0, 1.0, 0.0, Linear(Percent)),
    // Appended: voicing.
    Param("Legato", 0.0, 1.0, 0.0, Toggle),
    Param("Always Glide", 0.0, 1.0, 0.0, Toggle),
    Param("Glide Curve", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Master Tune (cents)", -100.0, 100.0, 0.0, Linear(Unitless)),
    // Appended: more effects.
    Param("Hyper On", 0.0, 1.0, 0.0, Toggle),
    Param("Hyper Rate", 0.05, 10.0, 0.6, Log(Hertz)),
    Param("Hyper Detune", 0.0, 1.0, 0.4, Linear(Percent)),
    Param(
        "Hyper Unison",
        1.0,
        HYPER_VOICES as f64,
        4.0,
        Steps(Unitless),
    ),
    Param("Hyper Mix", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Flanger On", 0.0, 1.0, 0.0, Toggle),
    Param("Flanger Rate", 0.02, 5.0, 0.3, Log(Hertz)),
    Param("Flanger Depth", 0.0, 1.0, 0.7, Linear(Percent)),
    Param("Flanger Feedback", -0.95, 0.95, 0.5, Linear(Percent)),
    Param("Flanger Mix", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Phaser On", 0.0, 1.0, 0.0, Toggle),
    Param("Phaser Rate", 0.02, 10.0, 0.4, Log(Hertz)),
    Param("Phaser Depth", 0.0, 1.0, 0.6, Linear(Percent)),
    Param("Phaser Feedback", -0.9, 0.9, 0.4, Linear(Percent)),
    Param("Phaser Mix", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Compressor On", 0.0, 1.0, 0.0, Toggle),
    Param("Compressor Threshold", -60.0, 0.0, -18.0, Linear(Decibels)),
    Param("Compressor Ratio", 1.0, 20.0, 4.0, Linear(Unitless)),
    Param("Compressor Attack", 0.1, 200.0, 10.0, Log(Milliseconds)),
    Param("Compressor Release", 5.0, 2_000.0, 120.0, Log(Milliseconds)),
    Param("Compressor Gain", 0.0, 24.0, 0.0, Linear(Decibels)),
    Param("EQ On", 0.0, 1.0, 0.0, Toggle),
    Param("EQ Low Freq", 20.0, 2_000.0, 120.0, Log(Hertz)),
    Param("EQ Low Gain", -18.0, 18.0, 0.0, Linear(Decibels)),
    Param("EQ High Freq", 500.0, 20_000.0, 9_000.0, Log(Hertz)),
    Param("EQ High Gain", -18.0, 18.0, 0.0, Linear(Decibels)),
    Param("FX Filter On", 0.0, 1.0, 0.0, Toggle),
    Param(
        "FX Filter Type",
        0.0,
        (FX_FILTER_TYPE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&FX_FILTER_TYPE_LABELS),
    ),
    Param("FX Filter Cutoff", 20.0, 20_000.0, 1_000.0, Log(Hertz)),
    Param("FX Filter Resonance", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("FX Filter Mix", 0.0, 1.0, 1.0, Linear(Percent)),
    Param(
        "Distortion Mode",
        0.0,
        (DISTORTION_MODE_LABELS.len() - 1) as f64,
        0.0,
        Choice(&DISTORTION_MODE_LABELS),
    ),
    // Appended: performance controls, for MIDI controller links.
    Param("Mod Wheel", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Aftertouch", 0.0, 1.0, 0.0, Linear(Percent)),
];
