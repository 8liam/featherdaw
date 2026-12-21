//! Factory presets for Tines. Tremolo Mode 0 pulses both sides, 1 pans.
//! Times are milliseconds, Drive decibels, rates and Tone hertz.

use super::factory::FactoryPreset;
use crate::builtin::TINES_ID;

const fn tines(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: TINES_ID,
        folder: "Instruments/Tines",
        name,
        values,
        sample: None,
    }
}

pub(super) const TINES_PRESETS: &[FactoryPreset] = &[
    // The default voice: a warm suitcase with a slow autopan.
    tines("Suitcase", &[]),
    // Hard-hit stage piano: off-centre pickup, preamp pushed, no tremolo.
    tines(
        "Stage Bark",
        &[
            ("Tine", 0.75),
            ("Bark", 0.85),
            ("Pickup", 0.6),
            ("Hammer", 0.6),
            ("Drive", 9.0),
            ("Tone", 7_000.0),
            ("Tremolo", 0.0),
            ("Level", 0.6),
        ],
    ),
    // Mostly tonebar, round and quiet, for chords under a vocal.
    tines(
        "Soft Tonebar",
        &[
            ("Tine", 0.25),
            ("Bark", 0.1),
            ("Bell", 0.1),
            ("Hammer", 0.2),
            ("Decay", 7_000.0),
            ("Tone", 3_500.0),
            ("Tremolo", 0.2),
            ("Tremolo Rate", 3.0),
            ("Tremolo Mode", 0.0),
            ("Level", 0.8),
        ],
    ),
    // Strong bell partial that rings on, for top lines.
    tines(
        "Bell Keys",
        &[
            ("Tine", 0.7),
            ("Bell", 0.8),
            ("Bell Decay", 1_200.0),
            ("Hammer", 0.5),
            ("Tone", 12_000.0),
            ("Tremolo", 0.15),
            ("Level", 0.6),
        ],
    ),
    // Dull, saturated and wobbly, with a loud damper.
    tines(
        "Dusty Keys",
        &[
            ("Tine", 0.5),
            ("Bark", 0.5),
            ("Release Noise", 0.6),
            ("Drive", 6.0),
            ("Tone", 2_500.0),
            ("Tremolo", 0.25),
            ("Tremolo Rate", 3.0),
            ("Tremolo Mode", 0.0),
            ("Chorus", 0.4),
            ("Chorus Rate", 0.4),
            ("Level", 0.75),
        ],
    ),
    // Wide chorus and a gentle pan, for slow songs.
    tines(
        "Chorus Ballad",
        &[
            ("Tine", 0.55),
            ("Bark", 0.3),
            ("Decay", 8_000.0),
            ("Release", 400.0),
            ("Tremolo", 0.15),
            ("Tremolo Rate", 2.0),
            ("Chorus", 0.8),
            ("Chorus Rate", 0.5),
        ],
    ),
    // A deep, quick autopan.
    tines(
        "Fast Pan",
        &[
            ("Tine", 0.65),
            ("Bark", 0.5),
            ("Tremolo", 0.75),
            ("Tremolo Rate", 7.0),
        ],
    ),
    // Short, glassy keys with a bright bell, for plugg melodies.
    tines(
        "Plugg Glass Keys",
        &[
            ("Tine", 0.8),
            ("Bark", 0.3),
            ("Bell", 0.6),
            ("Bell Decay", 600.0),
            ("Decay", 3_000.0),
            ("Tone", 12_000.0),
            ("Tremolo", 0.2),
            ("Chorus", 0.3),
            ("Level", 0.6),
        ],
    ),
];
