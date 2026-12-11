//! Factory presets for Grain Cloud. Each plays one of the bundled pack
//! samples. Windows: 0 Hann, 1 triangle, 2 trapezoid, 3 Gaussian.

use super::factory::FactoryPreset;
use crate::builtin::GRAIN_ID;

const fn grain(
    name: &'static str,
    sample: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: GRAIN_ID,
        folder: "Instruments/Grain Cloud",
        name,
        values,
        sample: Some(sample),
    }
}

const GLASS: &str = "Instruments/Synth/Pluck - Glass [C4].wav";
const LEAD: &str = "Instruments/Synth/Lead - Soft [A3].wav";
const AIR: &str = "FX/Riser - Air.wav";
const BREAK: &str = "Loops/Break - 140 BPM.wav";
const SUB: &str = "Instruments/Bass/Bass - Sub [F1].wav";

pub(super) const GRAIN_PRESETS: &[FactoryPreset] = &[
    grain(
        "Glass Shimmer",
        GLASS,
        &[
            ("Root Key (MIDI)", 60.0),
            ("Position", 0.1),
            ("Position Spread", 0.2),
            ("Grain Size", 120.0),
            ("Density", 40.0),
            ("Pitch Spread", 0.1),
            ("Reverse", 0.3),
            ("Window", 3.0),
            ("Stereo Spread", 0.9),
            ("Attack", 400.0),
            ("Release", 2_000.0),
        ],
    ),
    grain(
        "Frozen Lead",
        LEAD,
        &[
            ("Position", 0.4),
            ("Position Spread", 0.02),
            ("Grain Size", 150.0),
            ("Density", 60.0),
            ("Spray", 0.5),
            ("Attack", 300.0),
            ("Release", 1_500.0),
        ],
    ),
    grain(
        "Reverse Cloud",
        LEAD,
        &[
            ("Position", 0.3),
            ("Position Spread", 0.1),
            ("Grain Size", 220.0),
            ("Density", 25.0),
            ("Spray", 0.6),
            ("Reverse", 1.0),
            ("Stereo Spread", 0.8),
            ("Attack", 200.0),
            ("Release", 1_200.0),
        ],
    ),
    grain(
        "Air Texture",
        AIR,
        &[
            ("Root Key (MIDI)", 48.0),
            ("Position", 0.5),
            ("Position Spread", 0.4),
            ("Scan", 0.1),
            ("Grain Size", 60.0),
            ("Density", 80.0),
            ("Pitch Spread", 2.0),
            ("Window", 1.0),
            ("Stereo Spread", 1.0),
            ("Attack", 800.0),
            ("Release", 2_500.0),
        ],
    ),
    grain(
        "Break Stutter",
        BREAK,
        &[
            ("Root Key (MIDI)", 48.0),
            ("Position", 0.0),
            ("Position Spread", 0.0),
            ("Scan", 0.5),
            ("Grain Size", 45.0),
            ("Density", 16.0),
            ("Spray", 0.0),
            ("Window", 2.0),
            ("Stereo Spread", 0.2),
            ("Attack", 2.0),
            ("Release", 120.0),
        ],
    ),
    grain(
        "Sub Swarm",
        SUB,
        &[
            ("Root Key (MIDI)", 29.0),
            ("Position", 0.2),
            ("Position Spread", 0.1),
            ("Grain Size", 90.0),
            ("Density", 50.0),
            ("Pitch Spread", 0.05),
            ("Stereo Spread", 0.3),
            ("Attack", 30.0),
            ("Release", 400.0),
        ],
    ),
];
