//! Vocoder presets. Five play the internal carrier, so they talk as soon as
//! a voice comes in; two read a synth sent to the track's sidechain; two
//! play the notes of a channel whose note target is the vocoder's track.

use super::factory::FactoryPreset;
use crate::builtin::VOCODER_ID;

const fn vocoder(name: &'static str, values: &'static [(&'static str, f64)]) -> FactoryPreset {
    FactoryPreset {
        processor: VOCODER_ID,
        folder: "Effects/Vocoder",
        name,
        values,
        sample: None,
    }
}

/// Bands by index: 0 is 8, 1 is 16, 2 is 24, 3 is 32. Carriers: 0 Saw,
/// 1 Pulse, 2 Noise, 3 Saw and noise. Chords: 1 Fifth, 3 Major, 4 Stack.
/// 4 Supersaw. Carrier source 1 is Sidechain, 2 MIDI.
pub(super) const VOCODER_PRESETS: &[FactoryPreset] = &[
    vocoder(
        "Classic Robot",
        &[("Bands", 1.0), ("Pitch (MIDI)", 45.0), ("Sibilance", 0.3)],
    ),
    vocoder(
        "Talking Synth",
        &[
            ("Carrier source", 1.0),
            ("Bands", 3.0),
            ("Band width", 1.2),
            ("Attack", 2.0),
            ("Release", 40.0),
            ("Sibilance", 0.35),
        ],
    ),
    vocoder(
        "Sidechain Choir",
        &[
            ("Carrier source", 1.0),
            ("Bands", 2.0),
            ("Band width", 1.6),
            ("Attack", 8.0),
            ("Release", 220.0),
            ("Sibilance", 0.15),
            ("Mix", 0.9),
        ],
    ),
    vocoder(
        "Glass Stack",
        &[
            ("Carrier", 3.0),
            ("Chord", 4.0),
            ("Pitch (MIDI)", 48.0),
            ("Bands", 2.0),
            ("Release", 180.0),
            ("Sibilance", 0.2),
        ],
    ),
    vocoder(
        "Whisper Bank",
        &[
            ("Carrier", 2.0),
            ("Bands", 3.0),
            ("Band width", 1.5),
            ("Sibilance", 0.45),
            ("Output", 3.0),
        ],
    ),
    vocoder(
        "Low Formant Fifths",
        &[
            ("Chord", 1.0),
            ("Pitch (MIDI)", 36.0),
            ("Formant shift", -6.0),
            ("Sibilance", 0.25),
        ],
    ),
    vocoder(
        "Pocket Radio",
        &[
            ("Carrier", 1.0),
            ("Bands", 0.0),
            ("Pitch (MIDI)", 52.0),
            ("Low band", 300.0),
            ("High band", 3_500.0),
            ("Band width", 0.6),
            ("Mix", 0.85),
        ],
    ),
    vocoder(
        "MIDI Choir",
        &[
            ("Carrier source", 2.0),
            ("Carrier", 4.0),
            ("Detune", 0.5),
            ("Bands", 2.0),
            ("Band width", 1.3),
            ("Release", 120.0),
            ("Note release", 350.0),
            ("Sibilance", 0.25),
        ],
    ),
    vocoder(
        "MIDI Glide Lead",
        &[
            ("Carrier source", 2.0),
            ("Glide", 80.0),
            ("Note release", 90.0),
            ("Bands", 1.0),
            ("Sibilance", 0.3),
        ],
    ),
];
