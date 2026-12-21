//! Factory presets for Bellwood. Model 0 is Wood Bar, 1 Metal Bar, 2 Free
//! Bar, 3 Bell, 4 Tine and 5 Glass. Decay and Release are milliseconds,
//! Tone hertz, Tune semitones.

use super::factory::FactoryPreset;
use crate::builtin::BELLWOOD_ID;

const fn bellwood(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: BELLWOOD_ID,
        folder: "Instruments/Bellwood",
        name,
        values,
        sample: None,
    }
}

pub(super) const BELLWOOD_PRESETS: &[FactoryPreset] = &[
    // The default voice: a wooden bar over a half-open tube.
    bellwood("Rosewood", &[]),
    // Yarn mallets on low bars with the tube wide open: round and warm.
    bellwood(
        "Soft Yarn",
        &[
            ("Hardness", 0.12),
            ("Mallet Noise", 0.05),
            ("Velocity Hardness", 0.2),
            ("Resonator", 0.85),
            ("Decay", 3_000.0),
            ("Tone", 8_000.0),
        ],
    ),
    // Metal bars with the motor turning and the pedal down.
    bellwood(
        "Motor Vibes",
        &[
            ("Model", 1.0),
            ("Hardness", 0.35),
            ("Resonator", 0.7),
            ("Decay", 5_000.0),
            ("Motor", 0.45),
            ("Motor Rate", 5.5),
            ("Sustain", 1.0),
            ("Release", 600.0),
        ],
    ),
    // A short, heavily damped wooden bar an octave down, for bouncing
    // log-drum bass lines.
    bellwood(
        "Log Drum",
        &[
            ("Hardness", 0.6),
            ("Mallet Noise", 0.1),
            ("Position", 0.1),
            ("Decay", 700.0),
            ("Damping", 0.8),
            ("Resonator", 0.25),
            ("Tune", -12.0),
            ("Spread", 0.1),
            ("Level", 0.8),
        ],
    ),
    // Hard mallets on small steel bars an octave up.
    bellwood(
        "Glock Sparkle",
        &[
            ("Model", 2.0),
            ("Hardness", 0.9),
            ("Decay", 3_500.0),
            ("Damping", 0.15),
            ("Resonator", 0.0),
            ("Tone", 18_000.0),
            ("Tune", 12.0),
            ("Level", 0.6),
        ],
    ),
    // A heavy bell an octave down with a long hum.
    bellwood(
        "Tower Bell",
        &[
            ("Model", 3.0),
            ("Hardness", 0.7),
            ("Decay", 9_000.0),
            ("Damping", 0.1),
            ("Resonator", 0.0),
            ("Spread", 0.2),
            ("Tune", -12.0),
            ("Sustain", 1.0),
        ],
    ),
    // A plucked steel tine on a small box.
    bellwood(
        "Thumb Piano",
        &[
            ("Model", 4.0),
            ("Hardness", 0.6),
            ("Mallet Noise", 0.3),
            ("Position", 0.6),
            ("Decay", 1_800.0),
            ("Resonator", 0.3),
        ],
    ),
    // A struck glass bowl left ringing, with a slow swell.
    bellwood(
        "Glass Bowl",
        &[
            ("Model", 5.0),
            ("Hardness", 0.2),
            ("Mallet Noise", 0.0),
            ("Decay", 12_000.0),
            ("Damping", 0.05),
            ("Resonator", 0.0),
            ("Motor", 0.15),
            ("Motor Rate", 1.2),
            ("Sustain", 1.0),
            ("Spread", 0.7),
        ],
    ),
    // Bright, slightly stretched bells for trap and plugg melodies.
    bellwood(
        "Plugg Bells",
        &[
            ("Model", 2.0),
            ("Hardness", 0.75),
            ("Stretch", 0.3),
            ("Decay", 2_000.0),
            ("Damping", 0.4),
            ("Resonator", 0.1),
            ("Tone", 12_000.0),
            ("Spread", 0.6),
        ],
    ),
    // A dull tine behind a closed tone: dusty lo-fi kalimba.
    bellwood(
        "Dusty Kalimba",
        &[
            ("Model", 4.0),
            ("Hardness", 0.4),
            ("Mallet Noise", 0.35),
            ("Decay", 1_200.0),
            ("Damping", 0.5),
            ("Tone", 4_500.0),
            ("Resonator", 0.2),
        ],
    ),
];
