//! Presets of Tape, Ducker and Grit.

use super::factory::FactoryPreset;
use crate::builtin::{DUCKER_ID, GRIT_ID, TAPE_ID};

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

const TAPE: &str = "Effects/Tape";
const DUCKER: &str = "Effects/Ducker";
const GRIT: &str = "Effects/Grit";

/// Ducker rates by index: 2 is 1/2, 3 is 1/4, 4 is 1/8. Shapes: 0 Pump,
/// 1 Smooth. Trigger 1 is Sidechain. Grit shapes: 1 Hard, 2 Warm.
pub(super) const FX_PACK: &[FactoryPreset] = &[
    preset(
        TAPE_ID,
        TAPE,
        "Warm Bus",
        &[
            ("Drive", 4.0),
            ("Bias", 0.1),
            ("Wow", 0.05),
            ("Flutter", 0.05),
            ("Head bump", 2.0),
        ],
    ),
    preset(
        TAPE_ID,
        TAPE,
        "Cassette Wobble",
        &[
            ("Drive", 9.0),
            ("Bias", 0.35),
            ("Wow", 0.6),
            ("Flutter", 0.4),
            ("Hiss", 0.35),
            ("Roll-off", 8_000.0),
            ("Output", -3.0),
        ],
    ),
    preset(
        TAPE_ID,
        TAPE,
        "Hot Reel",
        &[
            ("Drive", 14.0),
            ("Bias", 0.4),
            ("Head bump", 4.0),
            ("Bump freq", 60.0),
            ("Output", -6.0),
        ],
    ),
    preset(
        DUCKER_ID,
        DUCKER,
        "Pump 1-4",
        &[("Rate", 3.0), ("Shape", 0.0)],
    ),
    preset(
        DUCKER_ID,
        DUCKER,
        "Pump 1-8",
        &[("Rate", 4.0), ("Shape", 0.0), ("Tension", -0.3)],
    ),
    preset(
        DUCKER_ID,
        DUCKER,
        "Swell 1-2",
        &[("Rate", 2.0), ("Shape", 1.0), ("Depth", 0.7)],
    ),
    preset(
        DUCKER_ID,
        DUCKER,
        "Kick Sidechain",
        &[("Trigger", 1.0), ("Threshold", -24.0), ("Depth", 0.85)],
    ),
    preset(
        GRIT_ID,
        GRIT,
        "Drum Bus Grit",
        &[
            ("Drive", 8.0),
            ("Punch", -6.0),
            ("Sensitivity", 0.6),
            ("Ceiling", -1.0),
            ("Output", -2.0),
        ],
    ),
    preset(
        GRIT_ID,
        GRIT,
        "808 Crunch",
        &[
            ("Drive", 14.0),
            ("Punch", 0.0),
            ("Shape", 2.0),
            ("Tone", 9_000.0),
            ("Output", -3.0),
        ],
    ),
    preset(
        GRIT_ID,
        GRIT,
        "Slam Hits",
        &[
            ("Drive", 6.0),
            ("Punch", 9.0),
            ("Sensitivity", 0.8),
            ("Shape", 1.0),
            ("Ceiling", -3.0),
            ("Output", -2.0),
        ],
    ),
];
