//! Presets of the vocal pack: De-esser, Doubler and Vocal Rider.

use super::factory::FactoryPreset;
use crate::builtin::{DEESSER_ID, DOUBLER_ID, RIDER_ID};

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

const DEESSER: &str = "Effects/De-esser";
const DOUBLER: &str = "Effects/Doubler";
const RIDER: &str = "Effects/Vocal Rider";

/// De-esser modes: 0 Split, 1 Wide. Doubler Mix 1 is the doubles only,
/// for a send.
pub(super) const VOCAL_PACK: &[FactoryPreset] = &[
    preset(
        DEESSER_ID,
        DEESSER,
        "Gentle Ess",
        &[("Frequency", 6_500.0), ("Threshold", -26.0), ("Range", 5.0)],
    ),
    preset(
        DEESSER_ID,
        DEESSER,
        "Bright Vocal Tamer",
        &[
            ("Frequency", 5_000.0),
            ("Threshold", -34.0),
            ("Range", 10.0),
            ("Release", 40.0),
        ],
    ),
    preset(
        DEESSER_ID,
        DEESSER,
        "Wide Lisp Fix",
        &[
            ("Frequency", 4_500.0),
            ("Threshold", -30.0),
            ("Range", 6.0),
            ("Mode", 1.0),
            ("Release", 80.0),
        ],
    ),
    preset(
        DOUBLER_ID,
        DOUBLER,
        "Tight Double",
        &[
            ("Delay", 10.0),
            ("Variation", 0.3),
            ("Width", 0.7),
            ("Mix", 0.35),
        ],
    ),
    preset(
        DOUBLER_ID,
        DOUBLER,
        "Wide Hook Stack",
        &[
            ("Voices", 4.0),
            ("Delay", 18.0),
            ("Variation", 0.6),
            ("Width", 1.0),
            ("Mix", 0.45),
            ("Low cut", 250.0),
        ],
    ),
    preset(
        DOUBLER_ID,
        DOUBLER,
        "Double Send",
        &[
            ("Voices", 2.0),
            ("Delay", 14.0),
            ("Variation", 0.5),
            ("Width", 0.9),
            ("Mix", 1.0),
            ("Low cut", 200.0),
        ],
    ),
    preset(
        RIDER_ID,
        RIDER,
        "Steady Lead",
        &[("Target", -18.0), ("Range", 9.0), ("Speed", 0.45)],
    ),
    preset(
        RIDER_ID,
        RIDER,
        "Quick Rap Ride",
        &[
            ("Target", -16.0),
            ("Range", 12.0),
            ("Speed", 0.8),
            ("Gate", -45.0),
        ],
    ),
    preset(
        RIDER_ID,
        RIDER,
        "Gentle Ballad",
        &[
            ("Target", -20.0),
            ("Range", 6.0),
            ("Speed", 0.2),
            ("Gate", -55.0),
        ],
    ),
];
