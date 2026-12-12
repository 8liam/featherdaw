//! Factory presets for Strand. Mode 0 plucks, 1 bows. Times are
//! milliseconds.

use super::factory::FactoryPreset;
use crate::builtin::STRAND_ID;

pub(super) const fn strand(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: STRAND_ID,
        folder: "Instruments/Strand",
        name,
        values,
        sample: None,
    }
}

pub(super) const STRAND_PRESETS: &[FactoryPreset] = &[
    strand(
        "Nylon Pluck",
        &[
            ("Decay", 2_500.0),
            ("Damping", 0.6),
            ("Pick Position", 0.2),
            ("Pick Hardness", 0.4),
            ("Body Mix", 0.4),
        ],
    ),
    strand(
        "Steel Pluck",
        &[
            ("Decay", 5_000.0),
            ("Damping", 0.2),
            ("Pick Position", 0.1),
            ("Pick Hardness", 0.85),
            ("Body Mix", 0.3),
            ("Body Size", 0.6),
        ],
    ),
    strand(
        "Concert Harp",
        &[
            ("Decay", 7_000.0),
            ("Damping", 0.35),
            ("Pick Position", 0.45),
            ("Pick Hardness", 0.5),
            ("Body Mix", 0.25),
            ("Body Size", 0.8),
            ("Release", 2_000.0),
            ("Polyphony", 16.0),
        ],
    ),
    strand(
        "Muted Pluck",
        &[
            ("Decay", 350.0),
            ("Damping", 0.85),
            ("Pick Position", 0.12),
            ("Pick Hardness", 0.7),
            ("Release", 60.0),
        ],
    ),
    strand(
        "Round Bass",
        &[
            ("Decay", 2_500.0),
            ("Damping", 0.8),
            ("Pick Position", 0.25),
            ("Pick Hardness", 0.3),
            ("Body Mix", 0.15),
            ("Body Size", 0.1),
            ("Release", 120.0),
            ("Polyphony", 2.0),
        ],
    ),
    strand(
        "Bright Zither",
        &[
            ("Decay", 9_000.0),
            ("Damping", 0.1),
            ("Pick Position", 0.06),
            ("Pick Hardness", 1.0),
            ("Body Mix", 0.5),
            ("Body Size", 0.75),
            ("Release", 1_500.0),
        ],
    ),
    strand(
        "Slow Bow",
        &[
            ("Mode", 1.0),
            ("Decay", 4_000.0),
            ("Damping", 0.5),
            ("Pick Position", 0.12),
            ("Bow Pressure", 0.45),
            ("Bow Speed", 0.4),
            ("Bow Attack", 600.0),
            ("Bow Release", 700.0),
            ("Body Mix", 0.5),
            ("Body Size", 0.35),
        ],
    ),
    strand(
        "Bright Bow",
        &[
            ("Mode", 1.0),
            ("Decay", 6_000.0),
            ("Damping", 0.25),
            ("Pick Position", 0.08),
            ("Bow Pressure", 0.6),
            ("Bow Speed", 0.7),
            ("Bow Attack", 150.0),
            ("Body Mix", 0.4),
            ("Body Size", 0.6),
        ],
    ),
    strand(
        "Low Cello Bow",
        &[
            ("Mode", 1.0),
            ("Decay", 5_000.0),
            ("Damping", 0.55),
            ("Pick Position", 0.15),
            ("Bow Pressure", 0.55),
            ("Bow Speed", 0.55),
            ("Bow Attack", 250.0),
            ("Bow Release", 400.0),
            ("Body Mix", 0.6),
            ("Body Size", 0.15),
            ("Polyphony", 4.0),
        ],
    ),
    strand(
        "Glass Harp",
        &[
            ("Decay", 12_000.0),
            ("Damping", 0.05),
            ("Pick Position", 0.33),
            ("Pick Hardness", 0.2),
            ("Body Mix", 0.7),
            ("Body Size", 1.0),
            ("Release", 3_000.0),
        ],
    ),
];
