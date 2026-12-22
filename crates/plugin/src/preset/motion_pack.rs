//! Presets of the motion effects: Rotary and Tremolo.

use super::factory::FactoryPreset;
use crate::builtin::{ROTARY_ID, TREMOLO_ID};

const fn preset(
    processor: &'static str,
    folder: &'static str,
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor,
        folder,
        name,
        values,
        sample: None,
    }
}

const ROTARY: &str = "Effects/Rotary";
const TREMOLO: &str = "Effects/Tremolo";

/// Tremolo Sync choices: 0 is Off (free Rate), 4 is 1/16, 6 is 1/8, 8 is
/// 1/4. Shapes: 0 Sine, 1 Triangle, 2 Square, 3 S&H. Mode 1 is Auto-pan.
pub(super) const MOTION_PACK: &[FactoryPreset] = &[
    preset(
        ROTARY_ID,
        ROTARY,
        "Chorale",
        &[("Fast", 0.0), ("Doppler", 0.5), ("Amplitude", 0.5)],
    ),
    preset(
        ROTARY_ID,
        ROTARY,
        "Full Spin",
        &[
            ("Fast", 1.0),
            ("Doppler", 0.7),
            ("Amplitude", 0.7),
            ("Spread", 1.0),
        ],
    ),
    preset(
        ROTARY_ID,
        ROTARY,
        "Growl Cabinet",
        &[
            ("Fast", 1.0),
            ("Drive", 14.0),
            ("Balance", 0.6),
            ("Distance", 0.15),
            ("Output", -6.0),
        ],
    ),
    preset(
        ROTARY_ID,
        ROTARY,
        "Back Of The Room",
        &[
            ("Distance", 0.9),
            ("Spread", 0.5),
            ("Horn ramp", 1_200.0),
            ("Drum ramp", 5_000.0),
            ("Mix", 0.8),
        ],
    ),
    preset(
        TREMOLO_ID,
        TREMOLO,
        "Amp Tremolo",
        &[("Sync", 0.0), ("Rate", 5.5), ("Shape", 1.0), ("Depth", 0.5)],
    ),
    preset(
        TREMOLO_ID,
        TREMOLO,
        "Chop 1-16",
        &[
            ("Sync", 4.0),
            ("Shape", 2.0),
            ("Smooth", 0.1),
            ("Depth", 1.0),
        ],
    ),
    preset(
        TREMOLO_ID,
        TREMOLO,
        "Wide Pan 1-4",
        &[("Mode", 1.0), ("Sync", 8.0), ("Depth", 0.8)],
    ),
    preset(
        TREMOLO_ID,
        TREMOLO,
        "Random Steps",
        &[
            ("Sync", 6.0),
            ("Shape", 3.0),
            ("Smooth", 0.3),
            ("Depth", 0.7),
            ("Stereo phase", 0.5),
        ],
    ),
];
