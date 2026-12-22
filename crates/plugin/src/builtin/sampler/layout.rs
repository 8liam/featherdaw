//! Sampler's editor: the sample with its start and loop, the keyboard
//! around the root key, then filter, envelope and voicing.

use super::super::instrument::param_id;
use super::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, FilterShape, KeyMap, LayoutSpec, LayoutWidth, SampleMarks, SectionSpec, ValueOf,
    adsr, curve, envelope, filter_curve, keys, param, sample, slider,
};

const ROOT: ParamId = param_id(&SPECS, "Root Key (MIDI)");
const FILTER_TYPE: ParamId = param_id(&SPECS, "Filter Type");
const CUTOFF: ParamId = param_id(&SPECS, "Cutoff");
const RESONANCE: ParamId = param_id(&SPECS, "Resonance");
const OFFSET: ParamId = param_id(&SPECS, "Start Offset");
const LOOP: ParamId = param_id(&SPECS, "Loop");
const REVERSE: ParamId = param_id(&SPECS, "Reverse");
/// Filter Type labels, in value order.
const FILTER_SHAPES: [FilterShape; 4] = [
    FilterShape::Off,
    FilterShape::LowPass,
    FilterShape::HighPass,
    FilterShape::BandPass,
];

fn marks(value: ValueOf<'_>) -> SampleMarks {
    let offset = value(OFFSET).clamp(0.0, 1.0) as f32;
    let reversed = value(REVERSE) > 0.5;
    // Reversed, the offset trims the end that playback starts from.
    let (start, end) = if reversed {
        (0.0, 1.0 - offset)
    } else {
        (offset, 1.0)
    };
    SampleMarks {
        start,
        end,
        looped: value(LOOP) > 0.5,
        reversed,
        region: None,
    }
}

fn root(value: ValueOf<'_>) -> KeyMap {
    KeyMap::around(value(ROOT))
}

fn response(value: ValueOf<'_>) -> CurvePoints {
    let index = value(FILTER_TYPE).round().max(0.0) as usize;
    let shape = FILTER_SHAPES
        .get(index)
        .copied()
        .unwrap_or(FilterShape::Off);
    filter_curve(shape, value(CUTOFF), value(RESONANCE))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Sample").row([sample(marks)]).params([
                "Start Offset",
                "Loop",
                "Reverse",
            ]),
            SectionSpec::new("Keys").row([keys(root)]).params([
                "Root Key (MIDI)",
                "Bend Range",
                "Pitch Bend",
            ]),
            SectionSpec::new("Filter")
                .row([curve(response)])
                .row([param("Filter Type").label("Type")])
                .params(["Cutoff", "Resonance"]),
            SectionSpec::new("Envelope")
                .row([envelope("")])
                .row(adsr("")),
            SectionSpec::new("Output").row([param("Polyphony"), slider("Level")]),
        ],
    )
}
