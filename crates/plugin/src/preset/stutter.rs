//! Presets of Reelcut: one per factory pattern. The patterns themselves are
//! the factory bank an empty blob loads, so each preset picks its slot.

use super::factory::FactoryPreset;
use crate::builtin::STUTTER_ID;

const fn preset(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: STUTTER_ID,
        folder: "Effects/Reelcut",
        name,
        values,
        sample: None,
    }
}

/// Pattern slots count from 0; Length 1 is one bar, Trigger 0 is Bar.
pub(super) const STUTTER_PRESETS: &[FactoryPreset] = &[
    preset("Half-time", &[("Pattern", 0.0)]),
    preset("Triplet stutter", &[("Pattern", 1.0)]),
    preset("Tape stop", &[("Pattern", 2.0), ("Smooth", 5.0)]),
    preset("Reverse tail", &[("Pattern", 3.0)]),
    preset("Gate 1-16", &[("Pattern", 4.0), ("Smooth", 1.5)]),
    preset("Quarter repeat", &[("Pattern", 5.0)]),
    preset("Build roll", &[("Pattern", 6.0), ("Smooth", 2.0)]),
    preset("Beat pump", &[("Pattern", 7.0), ("Mix", 0.8)]),
];
