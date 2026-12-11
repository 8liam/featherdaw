//! Parameter specifications, in id order. See `config` for the layout.

use super::config::*;
use crate::ParamUnit::{Hertz, Milliseconds, None as Unitless, Percent, Semitones};
use crate::builtin::instrument::Param;
use crate::builtin::instrument::Scale::{Choice, Linear, Log, Steps};

macro_rules! layer {
    ($name:literal, $volume:expr) => {
        [
            Param(
                concat!($name, " Volume"),
                0.0,
                1.0,
                $volume,
                Linear(Percent),
            ),
            Param(concat!($name, " Pan"), -1.0, 1.0, 0.0, Linear(Percent)),
            Param(
                concat!($name, " Transpose"),
                -48.0,
                48.0,
                0.0,
                Steps(Semitones),
            ),
            Param(
                concat!($name, " Tune"),
                -100.0,
                100.0,
                0.0,
                Linear(Unitless),
            ),
            Param(concat!($name, " Key Low"), 0.0, 127.0, 0.0, Steps(Unitless)),
            Param(
                concat!($name, " Key High"),
                0.0,
                127.0,
                127.0,
                Steps(Unitless),
            ),
            Param(
                concat!($name, " Envelope"),
                0.0,
                1.0,
                0.0,
                Choice(ENVELOPES),
            ),
            Param(
                concat!($name, " Attack"),
                0.5,
                10_000.0,
                5.0,
                Log(Milliseconds),
            ),
            Param(
                concat!($name, " Decay"),
                1.0,
                20_000.0,
                400.0,
                Log(Milliseconds),
            ),
            Param(concat!($name, " Sustain"), 0.0, 1.0, 1.0, Linear(Percent)),
            Param(
                concat!($name, " Release"),
                1.0,
                20_000.0,
                250.0,
                Log(Milliseconds),
            ),
            Param(concat!($name, " Filter"), 0.0, 3.0, 0.0, Choice(FILTERS)),
            Param(
                concat!($name, " Cutoff"),
                20.0,
                20_000.0,
                8_000.0,
                Log(Hertz),
            ),
            Param(concat!($name, " Resonance"), 0.0, 1.0, 0.1, Linear(Percent)),
        ]
    };
}

const GLOBAL: [Param; LAYER_BASE] = [
    Param("Level", 0.0, 1.0, 0.8, Linear(Percent)),
    Param("Voice Mode", 0.0, 2.0, 0.0, Choice(VOICE_MODES)),
    Param("Glide", 0.0, 2_000.0, 0.0, Linear(Milliseconds)),
    Param("Polyphony", 1.0, MAX_VOICES as f64, 32.0, Steps(Unitless)),
    Param("Bend Range", 0.0, 48.0, 2.0, Steps(Semitones)),
    Param("Chorus Mix", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Chorus Rate", 0.05, 10.0, 0.8, Log(Hertz)),
    Param("Chorus Depth", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Delay Mix", 0.0, 1.0, 0.0, Linear(Percent)),
    Param("Delay Time", 1.0, 2_000.0, 300.0, Log(Milliseconds)),
    Param("Delay Feedback", 0.0, 0.95, 0.4, Linear(Percent)),
    Param("Reverb Mix", 0.0, 1.0, 0.15, Linear(Percent)),
    Param("Reverb Size", 0.0, 1.0, 0.5, Linear(Percent)),
    Param("Reverb Decay", 100.0, 20_000.0, 2_500.0, Log(Milliseconds)),
];

const LAYERS: [[Param; LAYER_STRIDE]; ATLAS_LAYERS] = [
    layer!("Layer 1", 1.0),
    layer!("Layer 2", 0.8),
    layer!("Layer 3", 0.8),
    layer!("Layer 4", 0.8),
];

/// Every parameter in id order.
pub(super) const SPECS: [Param; PARAM_COUNT] = {
    let mut specs = [GLOBAL[0]; PARAM_COUNT];
    let mut index = 0;
    while index < LAYER_BASE {
        specs[index] = GLOBAL[index];
        index += 1;
    }
    let mut layer = 0;
    while layer < ATLAS_LAYERS {
        let mut offset = 0;
        while offset < LAYER_STRIDE {
            specs[LAYER_BASE + layer * LAYER_STRIDE + offset] = LAYERS[layer][offset];
            offset += 1;
        }
        layer += 1;
    }
    specs
};
