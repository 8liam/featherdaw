//! Character effect presets: Floorline bass drive, Undertow tape, Grain
//! Haze granular and Dust Deck tape and vinyl aging, set up for the
//! underground rap and lo-fi genres. Their genres live in the palette's
//! effect table.

use super::factory::FactoryPreset;
use crate::builtin::{DUSTDECK_ID, FLOORLINE_ID, GRAINHAZE_ID, UNDERTOW_ID};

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

const fn dustdeck(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: DUSTDECK_ID,
        folder: "Effects/Dust Deck",
        name,
        values,
        sample: None,
    }
}

/// Floorline shapes by index: 0 Soft, 3 Asym, 4 Tube. Dust Deck tape
/// speeds by index: 0 is 1.875 ips, 1 is 3.75, 2 is 7.5, 3 is 15.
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
        "Ambient Drift Bed",
        &[
            ("Grain Size", 250.0),
            ("Density", 32.0),
            ("Position Spread", 800.0),
            ("Feedback", 0.4),
            ("Mix", 0.5),
        ],
    ),
    dustdeck(
        "Light Tape",
        &[
            ("Tape speed", 2.0),
            ("Wow", 0.15),
            ("Flutter", 0.1),
            ("Saturation", 0.25),
            ("Head bump", 2.0),
            ("Hiss", 0.1),
        ],
    ),
    dustdeck(
        "Worn Cassette",
        &[
            ("Wear", 0.4),
            ("Tape speed", 1.0),
            ("Wow", 0.35),
            ("Flutter", 0.3),
            ("Stereo wobble", 0.3),
            ("Saturation", 0.4),
            ("Hiss", 0.3),
        ],
    ),
    dustdeck(
        "Dusty Vinyl",
        &[
            ("Tape speed", 2.0),
            ("Crackle", 0.6),
            ("Crackle density", 25.0),
            ("Dust", 0.5),
            ("Pops", 0.2),
            ("Rumble", 0.3),
        ],
    ),
    dustdeck(
        "Broken VHS",
        &[
            ("Tape speed", 0.0),
            ("Wow", 0.8),
            ("Wow rate", 1.6),
            ("Flutter", 0.6),
            ("Flutter rate", 12.0),
            ("Stereo wobble", 0.8),
            ("Saturation", 0.5),
            ("Hiss", 0.4),
            ("Mix", 0.85),
        ],
    ),
    dustdeck(
        "Lofi Melody",
        &[
            ("Wear", 0.5),
            ("Tape speed", 1.0),
            ("Crackle", 0.3),
            ("Dust", 0.2),
            ("Mix", 0.8),
        ],
    ),
    dustdeck(
        "Plugg Dust",
        &[
            ("Tape speed", 2.0),
            ("Wow", 0.2),
            ("Stereo wobble", 0.4),
            ("Crackle", 0.35),
            ("Crackle density", 12.0),
            ("Dust", 0.3),
            ("Mix", 0.6),
        ],
    ),
];
