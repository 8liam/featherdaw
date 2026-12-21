//! Presets of Tape.

use super::factory::FactoryPreset;
use crate::builtin::TAPE_ID;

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
];
