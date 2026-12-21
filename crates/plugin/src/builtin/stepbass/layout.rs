//! Step Bass's editor: the voice with its cycle and filter, then the pattern
//! drawn as a step strip above the steps in two halves.

use super::config::STEPS;
use super::params::*;
use crate::ParamId;
use crate::layout::{
    CurvePoints, FilterShape, LayoutSpec, LayoutWidth, SectionSpec, StepCell, ValueOf, WaveShape,
    curve, filter_curve, slider, steps, wave, wave_curve,
};

const STEP_FIELDS: [&str; 4] = ["Note", "On", "Accent", "Slide"];
/// Wave labels, in value order.
const SHAPES: [WaveShape; 2] = [WaveShape::Saw, WaveShape::Square];
/// The note range of a step, in semitones either way.
const NOTE_RANGE: f64 = 12.0;

fn id(index: usize) -> ParamId {
    ParamId(index as u32)
}

fn shape(value: ValueOf<'_>) -> CurvePoints {
    let choice = value(id(WAVE)).round().max(0.0) as usize;
    wave_curve(SHAPES.get(choice).copied().unwrap_or(WaveShape::Saw))
}

fn response(value: ValueOf<'_>) -> CurvePoints {
    filter_curve(
        FilterShape::LowPass,
        value(id(CUTOFF)),
        value(id(RESONANCE)),
    )
}

fn pattern(value: ValueOf<'_>) -> Vec<StepCell> {
    let length = value(id(LENGTH)).round().max(0.0) as usize;
    (0..STEPS)
        .map(|step| {
            let field = |offset: usize| value(id(STEP + step * STEP_STRIDE + offset));
            StepCell {
                level: ((field(STEP_NOTE) + NOTE_RANGE) / (2.0 * NOTE_RANGE)) as f32,
                on: field(STEP_ON) > 0.5,
                accent: field(STEP_ACCENT) > 0.5,
                slide: field(STEP_SLIDE) > 0.5,
                active: step < length,
            }
        })
        .collect()
}

/// Steps `first` to `first + STEPS / 2 - 1`, one row per field.
fn half(first: usize) -> SectionSpec {
    let last = first + STEPS / 2 - 1;
    STEP_FIELDS.iter().fold(
        SectionSpec::new(format!("Steps {first}-{last}")).prefix("Step "),
        |section, field| section.params((first..=last).map(|step| format!("Step {step} {field}"))),
    )
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide)
        .tab(
            "Voice",
            vec![
                SectionSpec::new("Oscillator")
                    .row([wave(shape)])
                    .params(["Wave", "Tune", "Slide", "Drive"]),
                SectionSpec::new("Filter").row([curve(response)]).params([
                    "Cutoff",
                    "Resonance",
                    "Env Mod",
                    "Decay",
                    "Accent",
                ]),
                SectionSpec::new("Output").row([slider("Level")]),
            ],
        )
        .tab(
            "Sequencer",
            vec![
                SectionSpec::new("Sequencer").row([steps(pattern)]).params([
                    "Sequencer",
                    "Step Rate",
                    "Length",
                    "Gate",
                ]),
                half(1),
                half(STEPS / 2 + 1),
            ],
        )
}
