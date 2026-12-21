//! The basic synth's editor.

use super::config::{CUTOFF, RESONANCE, WAVE};
use crate::ParamId;
use crate::layout::{
    CurvePoints, FilterShape, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, WaveShape, adsr,
    curve, envelope, filter_curve, slider, wave, wave_curve,
};

/// Wave labels, in value order: Saw, Square, Sine.
const SHAPES: [WaveShape; 3] = [WaveShape::Saw, WaveShape::Square, WaveShape::Sine];

fn shape(value: ValueOf<'_>) -> CurvePoints {
    let index = value(ParamId(WAVE)).round().max(0.0) as usize;
    wave_curve(SHAPES.get(index).copied().unwrap_or(WaveShape::Saw))
}

fn response(value: ValueOf<'_>) -> CurvePoints {
    filter_curve(
        FilterShape::LowPass,
        value(ParamId(CUTOFF)),
        value(ParamId(RESONANCE)),
    )
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Oscillator")
                .row([wave(shape)])
                .params(["Wave"]),
            SectionSpec::new("Filter")
                .row([curve(response)])
                .params(["Cutoff", "Resonance"]),
            SectionSpec::new("Envelope")
                .row([envelope("")])
                .row(adsr("")),
            SectionSpec::new("Output").row([slider("Gain")]),
        ],
    )
}
