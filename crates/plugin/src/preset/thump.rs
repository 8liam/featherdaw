//! Factory presets for Thump. Glide Mode 0 glides only between overlapping
//! notes, 1 into every note. Times are milliseconds, Drive decibels.

use super::factory::FactoryPreset;
use crate::builtin::THUMP_ID;

const fn thump(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: THUMP_ID,
        folder: "Instruments/Thump",
        name,
        values,
        sample: None,
    }
}

pub(super) const THUMP_PRESETS: &[FactoryPreset] = &[
    // Short, driven 808 with the kick a few milliseconds late.
    thump(
        "Plugg Late Thump",
        &[
            ("Body", 0.05),
            ("Drop", 5.0),
            ("Drop Time", 30.0),
            ("Hold", 60.0),
            ("Decay", 450.0),
            ("Release", 60.0),
            ("Drive", 14.0),
            ("Tone", 4_500.0),
            ("Kick Level", 0.7),
            ("Kick Punch", 0.6),
            ("Kick Offset", 12.0),
            ("Level", 0.6),
        ],
    ),
    // Long soft-attack sine sub.
    thump(
        "Jerk Deep Sub",
        &[
            ("Body", 0.5),
            ("Drop", 0.0),
            ("Hold", 300.0),
            ("Decay", 4_000.0),
            ("Release", 250.0),
            ("Glide", 60.0),
            ("Drive", 0.0),
            ("Tone", 1_200.0),
            ("Level", 0.6),
        ],
    ),
    // Distorted triangle 808 that slides into every note.
    thump(
        "Rage Grit 808",
        &[
            ("Body", 0.1),
            ("Shape", 0.4),
            ("Drop", 9.0),
            ("Drop Time", 50.0),
            ("Decay", 2_500.0),
            ("Release", 150.0),
            ("Glide", 120.0),
            ("Glide Mode", 1.0),
            ("Drive", 26.0),
            ("Tone", 6_000.0),
            ("Kick Level", 0.4),
            ("Kick Offset", 0.0),
            ("Level", 0.5),
        ],
    ),
    // Clean long 808 with a legato glide.
    thump(
        "Long Glide 808",
        &[
            ("Body", 0.15),
            ("Drop", 7.0),
            ("Drop Time", 40.0),
            ("Decay", 3_000.0),
            ("Release", 200.0),
            ("Glide", 90.0),
            ("Drive", 4.0),
            ("Tone", 3_000.0),
            ("Level", 0.6),
        ],
    ),
];
