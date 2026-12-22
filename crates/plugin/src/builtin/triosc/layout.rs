//! TriOsc's editor: three oscillators with their cycles and the mix, then
//! filter, amp and voicing.

use super::super::instrument::{param_id, pitch_env_curve};
use super::params::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, FilterShape, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, WaveShape, adsr,
    curve, cycle, envelope, filter_curve, param, slider, wave,
};

const OSCILLATORS: usize = 3;
/// Wave labels, in value order.
const SHAPES: [WaveShape; 5] = [
    WaveShape::Sine,
    WaveShape::Triangle,
    WaveShape::Saw,
    WaveShape::Square,
    WaveShape::Noise,
];
/// Filter Type labels, in value order.
const FILTER_SHAPES: [FilterShape; 3] = [
    FilterShape::LowPass,
    FilterShape::HighPass,
    FilterShape::BandPass,
];
/// Wave, Coarse, Level and Phase of each oscillator.
const WAVE: [ParamId; OSCILLATORS] = [
    param_id(&SPECS, "Osc 1 Wave"),
    param_id(&SPECS, "Osc 2 Wave"),
    param_id(&SPECS, "Osc 3 Wave"),
];
const COARSE: [ParamId; OSCILLATORS] = [
    param_id(&SPECS, "Osc 1 Coarse"),
    param_id(&SPECS, "Osc 2 Coarse"),
    param_id(&SPECS, "Osc 3 Coarse"),
];
const LEVEL: [ParamId; OSCILLATORS] = [
    param_id(&SPECS, "Osc 1 Level"),
    param_id(&SPECS, "Osc 2 Level"),
    param_id(&SPECS, "Osc 3 Level"),
];
const PHASE: [ParamId; OSCILLATORS] = [
    param_id(&SPECS, "Osc 1 Phase"),
    param_id(&SPECS, "Osc 2 Phase"),
    param_id(&SPECS, "Osc 3 Phase"),
];
const FILTER_TYPE: ParamId = param_id(&SPECS, "Filter Type");
const CUTOFF: ParamId = param_id(&SPECS, "Cutoff");
const RESONANCE: ParamId = param_id(&SPECS, "Resonance");
const PITCH_ENV: [ParamId; 3] = [
    param_id(&SPECS, "Pitch Env Amount"),
    param_id(&SPECS, "Pitch Env Decay"),
    param_id(&SPECS, "Pitch Env Curve"),
];
/// Cycles of the first oscillator the mix picture shows.
const MIX_CYCLES: f64 = 2.0;

fn shape_of(value: ValueOf<'_>, index: usize) -> WaveShape {
    let choice = value(WAVE[index]).round().max(0.0) as usize;
    SHAPES.get(choice).copied().unwrap_or(WaveShape::Saw)
}

fn oscillator_shape<const INDEX: usize>(value: ValueOf<'_>) -> CurvePoints {
    let phase = value(PHASE[INDEX]);
    let shape = shape_of(value, INDEX);
    cycle(|x| shape.at(x + phase))
}

/// The three oscillators summed at their levels and tunings, scaled to fit.
fn mix(value: ValueOf<'_>) -> CurvePoints {
    let voices: Vec<(WaveShape, f64, f64, f64)> = (0..OSCILLATORS)
        .map(|index| {
            let ratio = (value(COARSE[index]) / 12.0).exp2();
            (
                shape_of(value, index),
                ratio,
                value(LEVEL[index]),
                value(PHASE[index]),
            )
        })
        .collect();
    let total: f64 = voices.iter().map(|(_, _, level, _)| level).sum();
    let scale = if total > 0.0 { 1.0 / total } else { 0.0 };
    cycle(|x| {
        voices
            .iter()
            .map(|(shape, ratio, level, phase)| shape.at(x * MIX_CYCLES * ratio + phase) * level)
            .sum::<f64>()
            * scale
    })
}

fn response(value: ValueOf<'_>) -> CurvePoints {
    let choice = value(FILTER_TYPE).round().max(0.0) as usize;
    let shape = FILTER_SHAPES
        .get(choice)
        .copied()
        .unwrap_or(FilterShape::LowPass);
    filter_curve(shape, value(CUTOFF), value(RESONANCE))
}

fn pitch(value: ValueOf<'_>) -> CurvePoints {
    pitch_env_curve(PITCH_ENV.map(value))
}

fn oscillator(index: usize) -> SectionSpec {
    let prefix = format!("Osc {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    let picture = match index {
        0 => wave(oscillator_shape::<0>),
        1 => wave(oscillator_shape::<1>),
        _ => wave(oscillator_shape::<2>),
    };
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .row([picture, param(field("Wave"))])
        .params([field("Coarse"), field("Fine (cents)"), field("Phase")])
        .params([field("Level"), field("Pan")])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections: Vec<SectionSpec> = (0..OSCILLATORS).map(oscillator).collect();
    sections.extend([
        SectionSpec::new("Mix").row([wave(mix)]),
        SectionSpec::new("Filter")
            .prefix("Filter ")
            .row([curve(response)])
            .params(["Filter Type"])
            .params([
                "Cutoff",
                "Resonance",
                "Filter Envelope Amount",
                "Filter Key Tracking",
            ])
            .row([envelope("Filter ")])
            .row(adsr("Filter ")),
        SectionSpec::new("Amp")
            .prefix("Amp ")
            .row([envelope("Amp ")])
            .row(adsr("Amp ")),
        SectionSpec::new("Pitch envelope")
            .prefix("Pitch Env ")
            .row([wave(pitch)])
            .params(["Pitch Env Amount", "Pitch Env Decay", "Pitch Env Curve"]),
        SectionSpec::new("Unison").prefix("Unison ").params([
            "Unison Voices",
            "Unison Spread (cents)",
            "Unison Stereo Width",
        ]),
        SectionSpec::new("Voice").row([
            param("Voice Mode"),
            param("Glide"),
            param("Velocity Sensitivity"),
            slider("Level"),
        ]),
    ]);
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
