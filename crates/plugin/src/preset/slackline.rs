//! Presets of Slackline. They pick slots of the factory bank an empty blob
//! loads.

use super::factory::FactoryPreset;
use crate::builtin::SLACKLINE_ID;

const fn preset(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: SLACKLINE_ID,
        folder: "Effects/Slackline",
        name,
        values,
        sample: None,
    }
}

/// Slots count from 0, so each is one less than its label. Length 1 is one
/// bar.
pub(super) const SLACKLINE_PRESETS: &[FactoryPreset] = &[
    preset("Half-time", &[("Time slot", 1.0), ("Crossfade", 8.0)]),
    preset(
        "Tape stop",
        &[("Time slot", 5.0), ("Volume slot", 18.0), ("Release", 20.0)],
    ),
    preset(
        "Triplet stutter",
        &[("Time slot", 18.0), ("Crossfade", 3.0)],
    ),
    preset("Scratch", &[("Time slot", 25.0), ("Volume slot", 27.0)]),
    preset(
        "Trance gate",
        &[("Volume slot", 6.0), ("Attack", 3.0), ("Release", 25.0)],
    ),
    preset(
        "808 pump",
        &[
            ("Volume slot", 2.0),
            ("Volume mix", 0.9),
            ("Attack", 0.0),
            ("Release", 6.0),
        ],
    ),
    preset(
        "Reverse swell",
        &[
            ("Time slot", 12.0),
            ("Volume slot", 15.0),
            ("Crossfade", 10.0),
            ("Release", 10.0),
        ],
    ),
    preset(
        "Vinyl brake",
        &[("Time slot", 8.0), ("Volume slot", 18.0), ("Release", 20.0)],
    ),
];
