//! Presets of the vocal pack: De-esser, Doubler, Vocal Rider and Formant
//! Shifter, and the
//! Vocal Chain group, one preset per insert of a recorded lead vocal in
//! chain order: pitch corrector, de-esser, compressor, EQ, then the
//! doubler on a send.

use super::factory::FactoryPreset;
use crate::builtin::{
    COMPRESSOR_ID, DEESSER_ID, DOUBLER_ID, EQ_ID, FORMANT_ID, PITCH_CORRECTOR_ID, RIDER_ID,
};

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
const FORMANT: &str = "Effects/Formant Shifter";
/// Folder of the Vocal Chain group. Its presets are steps of one chain, so
/// they do not count towards an effect's own preset number.
pub(super) const CHAIN: &str = "Effects/Vocal Chain";

/// De-esser modes: 0 Split, 1 Wide. Doubler Mix 1 is the doubles only,
/// for a send. Formant Shifter modes: 0 Quality, 1 Low latency.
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
    preset(
        FORMANT_ID,
        FORMANT,
        "Bigger Voice",
        &[("Formant", -3.0), ("Throat", 0.4)],
    ),
    preset(
        FORMANT_ID,
        FORMANT,
        "Smaller Voice",
        &[("Formant", 3.5), ("Throat", -0.3)],
    ),
    preset(
        FORMANT_ID,
        FORMANT,
        "Octave Down Same Tone",
        &[("Pitch", -12.0)],
    ),
    preset(
        FORMANT_ID,
        FORMANT,
        "Live Character Lift",
        &[("Character", 0.6), ("Mode", 1.0)],
    ),
    // The chain: numbered so the folder lists in insert order.
    preset(
        PITCH_CORRECTOR_ID,
        CHAIN,
        "1 Tune",
        &[("Scale", 1.0), ("Speed", 40.0), ("Humanize", 0.4)],
    ),
    preset(
        DEESSER_ID,
        CHAIN,
        "2 De-ess",
        &[("Frequency", 6_000.0), ("Threshold", -28.0), ("Range", 6.0)],
    ),
    preset(
        COMPRESSOR_ID,
        CHAIN,
        "3 Compress",
        &[
            ("Threshold", -20.0),
            ("Ratio", 3.0),
            ("Attack", 10.0),
            ("Release", 120.0),
            ("Knee", 8.0),
            ("Makeup", 4.0),
        ],
    ),
    preset(
        EQ_ID,
        CHAIN,
        "4 Tone",
        &[
            ("Low cut on", 1.0),
            ("Low cut freq", 90.0),
            ("Peak 2 freq", 300.0),
            ("Peak 2 gain", -2.0),
            ("Peak 3 freq", 3_500.0),
            ("Peak 3 gain", 2.0),
            ("High shelf freq", 10_000.0),
            ("High shelf gain", 2.5),
        ],
    ),
    preset(
        DOUBLER_ID,
        CHAIN,
        "5 Double Send",
        &[
            ("Delay", 14.0),
            ("Variation", 0.5),
            ("Width", 1.0),
            ("Mix", 1.0),
            ("Low cut", 220.0),
        ],
    ),
];
