//! Character effect presets: Floorline bass drive, Undertow tape and Grain
//! Haze granular, set up for the underground rap and lo-fi genres. Their
//! genres live in the palette's effect table.

use super::factory::FactoryPreset;
use crate::builtin::{FLOORLINE_ID, GRAINHAZE_ID, UNDERTOW_ID};

const fn floorline(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: FLOORLINE_ID,
        folder: "Effects/Floorline",
        name,
        values,
        sample: None,
    }
}

const fn undertow(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: UNDERTOW_ID,
        folder: "Effects/Undertow",
        name,
        values,
        sample: None,
    }
}

const fn grainhaze(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: GRAINHAZE_ID,
        folder: "Effects/Grain Haze",
        name,
        values,
        sample: None,
    }
}

/// Floorline shapes by index: 0 Soft, 3 Asym, 4 Tube.
pub(super) const CHARACTER: &[FactoryPreset] = &[
    floorline(
        "Rage 808 Grit",
        &[
            ("Split", 120.0),
            ("Drive", 26.0),
            ("Shape", 3.0),
            ("High level", 2.0),
            ("Output", -4.0),
        ],
    ),
    floorline(
        "Jerk Sub Weight",
        &[
            ("Split", 90.0),
            ("Drive", 10.0),
            ("Sub level", 2.0),
            ("Tone", 6_000.0),
            ("Mix", 0.7),
        ],
    ),
    floorline(
        "Plugg Warm 808",
        &[
            ("Split", 110.0),
            ("Drive", 8.0),
            ("Shape", 4.0),
            ("Tone", 4_000.0),
            ("Output", -1.0),
        ],
    ),
    undertow(
        "Lofi Cassette",
        &[
            ("Age", 0.5),
            ("Wow", 0.3),
            ("Flutter", 0.2),
            ("Saturation", 0.3),
            ("Hiss", 0.15),
            ("Tone", 9_000.0),
        ],
    ),
    undertow(
        "Plugg Haze",
        &[
            ("Submerge", 0.35),
            ("Wow", 0.15),
            ("Tone", 12_000.0),
            ("Mix", 0.6),
        ],
    ),
    undertow(
        "Drowned Memory",
        &[
            ("Submerge", 0.8),
            ("Age", 0.4),
            ("Crackle", 0.2),
            ("Bits", 12.0),
        ],
    ),
    grainhaze(
        "Rage Octave Cloud",
        &[
            ("Pitch", 12.0),
            ("Grain Size", 120.0),
            ("Density", 24.0),
            ("Mix", 0.35),
        ],
    ),
    grainhaze(
        "Plugg Shimmer Dust",
        &[
            ("Pitch", 12.0),
            ("Random Pitch", 7.0),
            ("Scale Lock", 3.0),
            ("Mix", 0.3),
        ],
    ),
    grainhaze(
        "Ambient Freeze Bed",
        &[
            ("Grain Size", 250.0),
            ("Density", 32.0),
            ("Position Spread", 800.0),
            ("Feedback", 0.4),
            ("Mix", 0.5),
        ],
    ),
];
