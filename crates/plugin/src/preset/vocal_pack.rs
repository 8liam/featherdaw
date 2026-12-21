//! Presets of the vocal pack: De-esser, Doubler and Vocal Rider.

use super::factory::FactoryPreset;
use crate::builtin::DEESSER_ID;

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

/// De-esser modes: 0 Split, 1 Wide.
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
];
