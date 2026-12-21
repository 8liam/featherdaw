//! Presets of the reverb pack: Plate, Spring and Shimmer.

use super::factory::FactoryPreset;
use crate::builtin::{PLATE_ID, SPRING_ID};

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

const PLATE: &str = "Effects/Plate";
const SPRING: &str = "Effects/Spring";

pub(super) const REVERB_PACK: &[FactoryPreset] = &[
    preset(
        PLATE_ID,
        PLATE,
        "Vocal Plate",
        &[
            ("Predelay", 30.0),
            ("Decay", 1_800.0),
            ("Damping", 0.35),
            ("Modulation", 0.4),
            ("Mix", 0.22),
        ],
    ),
    preset(
        PLATE_ID,
        PLATE,
        "Snare Plate",
        &[
            ("Predelay", 0.0),
            ("Decay", 1_100.0),
            ("Damping", 0.15),
            ("Modulation", 0.2),
            ("Mix", 0.3),
        ],
    ),
    preset(
        PLATE_ID,
        PLATE,
        "Long Bright Plate",
        &[
            ("Predelay", 15.0),
            ("Decay", 6_500.0),
            ("Damping", 0.05),
            ("Modulation", 0.6),
            ("Width", 1.0),
            ("Mix", 0.35),
        ],
    ),
    preset(
        SPRING_ID,
        SPRING,
        "Surf Drip",
        &[
            ("Springs", 2.0),
            ("Tension", 0.35),
            ("Decay", 2_800.0),
            ("Drip", 0.9),
            ("Tone", 0.55),
            ("Mix", 0.4),
        ],
    ),
    preset(
        SPRING_ID,
        SPRING,
        "Dub Tank",
        &[
            ("Springs", 3.0),
            ("Tension", 0.2),
            ("Decay", 5_000.0),
            ("Drip", 0.7),
            ("Tone", 0.3),
            ("Mix", 0.45),
        ],
    ),
    preset(
        SPRING_ID,
        SPRING,
        "Tight Box",
        &[
            ("Springs", 1.0),
            ("Tension", 0.85),
            ("Decay", 900.0),
            ("Drip", 0.4),
            ("Tone", 0.7),
            ("Mix", 0.25),
        ],
    ),
];
