//! Grain Cloud's editor: the sample with the stretch grains read from, the
//! grain window, then pitch, envelope and output.

use super::super::instrument::param_id;
use super::params::SPECS;
use super::window;
use crate::ParamId;
use crate::layout::{
    CurvePoints, KeyMap, LayoutSpec, LayoutWidth, SampleMarks, SectionSpec, ValueOf, adsr, curve,
    envelope, keys, param, sample, slider,
};

const ROOT: ParamId = param_id(&SPECS, "Root Key (MIDI)");
const POSITION: ParamId = param_id(&SPECS, "Position");
const SPREAD: ParamId = param_id(&SPECS, "Position Spread");
const WINDOW: ParamId = param_id(&SPECS, "Window");
/// Points across the window picture.
const WINDOW_POINTS: usize = 64;

fn source(value: ValueOf<'_>) -> SampleMarks {
    let (position, spread) = (value(POSITION), value(SPREAD));
    let from = (position - spread).clamp(0.0, 1.0) as f32;
    let to = (position + spread).clamp(0.0, 1.0) as f32;
    SampleMarks {
        region: Some([from, to]),
        ..SampleMarks::default()
    }
}

fn root(value: ValueOf<'_>) -> KeyMap {
    KeyMap::around(value(ROOT))
}

fn grain_window(value: ValueOf<'_>) -> CurvePoints {
    let shape = value(WINDOW).round().max(0.0) as usize;
    (0..=WINDOW_POINTS)
        .map(|step| {
            let x = step as f64 / WINDOW_POINTS as f64;
            [x as f32, window(shape, x) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Source").row([sample(source)]).params([
                "Position",
                "Position Spread",
                "Scan",
            ]),
            SectionSpec::new("Keys")
                .row([keys(root)])
                .params(["Root Key (MIDI)"]),
            SectionSpec::new("Grains").row([curve(grain_window)]).row([
                param("Grain Size").label("Size"),
                param("Density").unit(" /s"),
                param("Spray"),
                param("Window"),
            ]),
            SectionSpec::new("Pitch").params(["Pitch", "Pitch Spread", "Reverse", "Stereo Spread"]),
            SectionSpec::new("Envelope")
                .row([envelope("")])
                .row(adsr("")),
            SectionSpec::new("Output")
                .params(["Polyphony"])
                .row([slider("Level")]),
        ],
    )
}
