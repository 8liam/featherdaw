//! Prism parameter list. The index of an entry is its saved id: append only,
//! never reorder.

use super::config::*;
use crate::ParamUnit::{Decibels, Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::{PITCH_ENV_SPECS, Param, Scale};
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
/// First parameter of each oscillator.
pub(super) const OSC: [usize; OSCILLATORS] = [0, OSC_STRIDE];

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
/// First parameter of each LFO.
pub(super) const LFO: [usize; LFOS] = [68, 73, 78, 83];

/// Offsets inside one modulation row.
pub(super) const MOD_SOURCE: usize = 0;
pub(super) const MOD_DEST: usize = 1;
pub(super) const MOD_AMOUNT: usize = 2;
/// First parameter of each modulation row.
pub(super) const MOD: [usize; MOD_SLOTS] = [88, 91, 94, 97, 100, 103, 106, 109];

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
pub(super) const DETUNE_CURVE: [usize; OSCILLATORS] = [136, 137];
/// Amount, decay and curve of the pitch envelope.
pub(super) const PITCH_ENV: usize = 138;
/// Linear unison detune at full amount, in cents, of each oscillator.
pub(super) const DETUNE_RANGE: [usize; OSCILLATORS] = [141, 142];

pub(super) const PARAM_COUNT: usize = 143;

pub(super) const SPECS: [Param; PARAM_COUNT] = [
    // Oscillator A.
    Param("A On", 0.0, 1.0, 1.0, Toggle),
    Param("A Table", 0.0, 10.0, 0.0, Choice(&TABLE_LABELS)),
    Param("A Position", 0.0, 1.0, 0.66, Linear(Percent)),
    Param("A Warp Mode", 0.0, 5.0, 0.0, Choice(&WARP_LABELS)),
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
    Param("B Table", 0.0, 10.0, 1.0, Choice(&TABLE_LABELS)),
    Param("B Position", 0.0, 1.0, 0.3, Linear(Percent)),
    Param("B Warp Mode", 0.0, 5.0, 0.0, Choice(&WARP_LABELS)),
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
    Param("F1 Type", 0.0, 4.0, 0.0, Choice(&FILTER_TYPE_LABELS)),
    Param("F1 Cutoff", 20.0, 20_000.0, 6_000.0, Log(Hertz)),
    Param("F1 Resonance", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("F1 Drive", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("F1 Key Track", 0.0, 1.0, 0.4, Linear(Percent)),
    // Filter 2.
    Param("F2 On", 0.0, 1.0, 0.0, Toggle),
    Param("F2 Type", 0.0, 4.0, 1.0, Choice(&FILTER_TYPE_LABELS)),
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
    Param("Mod 1 Source", 0.0, 10.0, 1.0, Choice(&SOURCE_LABELS)),
    Param("Mod 1 Destination", 0.0, 16.0, 11.0, Choice(&DEST_LABELS)),
    Param("Mod 1 Amount", -1.0, 1.0, 0.25, Linear(Percent)),
    Param("Mod 2 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 2 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 2 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 3 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 3 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 3 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 4 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 4 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 4 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 5 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 5 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 5 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 6 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 6 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 6 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 7 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 7 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
    Param("Mod 7 Amount", -1.0, 1.0, 0.0, Linear(Percent)),
    Param("Mod 8 Source", 0.0, 10.0, 0.0, Choice(&SOURCE_LABELS)),
    Param("Mod 8 Destination", 0.0, 16.0, 0.0, Choice(&DEST_LABELS)),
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
];
