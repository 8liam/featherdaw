//! Factory presets for Drawbar. Drawbars run 0 to 8, 16' first. Vibrato 0
//! is off, 1 to 3 are V1 to V3 and 4 to 6 C1 to C3; Speed 0 is slow and 1
//! fast; Perc Harmonic 0 is second and 1 third, Perc Decay 0 fast and 1
//! slow, Perc Volume 0 soft and 1 normal. Drive is decibels, Tone hertz.

use super::factory::FactoryPreset;
use crate::builtin::DRAWBAR_ID;

const fn drawbar(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: DRAWBAR_ID,
        folder: "Instruments/Drawbar",
        name,
        values,
        sample: None,
    }
}

pub(super) const DRAWBAR_PRESETS: &[FactoryPreset] = &[
    // The default voice: the three low drawbars out, C3 chorus, slow rotor.
    drawbar("Front Room", &[]),
    // Full gospel shout: low drawbars plus the 4' and 1', a pushed preamp
    // and the rotor up to speed.
    drawbar(
        "Sunday Shout",
        &[
            ("Drawbar 4'", 8.0),
            ("Drawbar 1'", 8.0),
            ("Key Click", 0.6),
            ("Drive", 9.0),
            ("Speed", 1.0),
            ("Level", 0.55),
        ],
    ),
    // Small-club jazz: low drawbars with soft third-harmonic percussion,
    // no scanner, slow rotor.
    drawbar(
        "Late Set",
        &[
            ("Percussion", 1.0),
            ("Perc Harmonic", 1.0),
            ("Perc Volume", 0.0),
            ("Vibrato", 0.0),
            ("Key Click", 0.5),
            ("Drive", 2.0),
            ("Leakage", 0.25),
        ],
    ),
    // Rock riffs: a cooked preamp with second-harmonic percussion and a
    // darker tone.
    drawbar(
        "Crunch Riff",
        &[
            ("Drawbar 4'", 6.0),
            ("Percussion", 1.0),
            ("Key Click", 0.6),
            ("Vibrato", 0.0),
            ("Drive", 22.0),
            ("Tone", 6_000.0),
            ("Balance", 0.6),
            ("Level", 0.5),
        ],
    ),
    // A soft flute stop for quiet passages: 8' and a little 4'.
    drawbar(
        "Quiet Flute",
        &[
            ("Drawbar 16'", 0.0),
            ("Drawbar 5 1/3'", 0.0),
            ("Drawbar 4'", 4.0),
            ("Key Click", 0.1),
            ("Vibrato", 5.0),
            ("Drive", 0.0),
            ("Tone", 7_000.0),
        ],
    ),
    // Every drawbar out, fast rotor: the loudest the organ gets.
    drawbar(
        "Wide Open",
        &[
            ("Drawbar 4'", 8.0),
            ("Drawbar 2 2/3'", 8.0),
            ("Drawbar 2'", 8.0),
            ("Drawbar 1 3/5'", 8.0),
            ("Drawbar 1 1/3'", 8.0),
            ("Drawbar 1'", 8.0),
            ("Drive", 10.0),
            ("Speed", 1.0),
            ("Level", 0.45),
        ],
    ),
    // A mellow bed for pads under a band: 16', a touch of 5 1/3' and 8'.
    drawbar(
        "Mellow Bed",
        &[
            ("Drawbar 5 1/3'", 3.0),
            ("Key Click", 0.1),
            ("Vibrato", 5.0),
            ("Drive", 0.0),
            ("Tone", 5_000.0),
            ("Balance", 0.4),
        ],
    ),
    // Funk stabs: snappy third percussion, loud click, no rotor.
    drawbar(
        "Percussive Funk",
        &[
            ("Percussion", 1.0),
            ("Perc Harmonic", 1.0),
            ("Key Click", 0.9),
            ("Vibrato", 0.0),
            ("Rotary", 0.0),
            ("Drive", 4.0),
        ],
    ),
    // A nasal reed from the middle drawbars, with light vibrato.
    drawbar(
        "Reed Nasal",
        &[
            ("Drawbar 16'", 0.0),
            ("Drawbar 5 1/3'", 0.0),
            ("Drawbar 8'", 6.0),
            ("Drawbar 4'", 8.0),
            ("Drawbar 2 2/3'", 7.0),
            ("Drawbar 2'", 6.0),
            ("Vibrato", 2.0),
            ("Drive", 5.0),
        ],
    ),
    // 16' and the top three: a bright, whistling registration with click.
    drawbar(
        "Whistle Top",
        &[
            ("Drawbar 5 1/3'", 0.0),
            ("Drawbar 8'", 0.0),
            ("Drawbar 1 3/5'", 8.0),
            ("Drawbar 1 1/3'", 8.0),
            ("Drawbar 1'", 8.0),
            ("Key Click", 0.8),
            ("Drive", 6.0),
            ("Speed", 1.0),
        ],
    ),
];
