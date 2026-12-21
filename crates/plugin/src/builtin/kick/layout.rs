//! Bass Drum's editor: the pitch sweep and the body's fall, each drawn.

use super::super::instrument::param_id;
use super::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve, fall_curve, slider,
};

const SWEEP: ParamId = param_id(&SPECS, "Pitch Sweep");
const SWEEP_TIME: ParamId = param_id(&SPECS, "Sweep Time");
const DECAY: ParamId = param_id(&SPECS, "Decay");
/// Milliseconds the pitch picture spans, the longest sweep.
const SWEEP_SPAN_MS: f64 = 300.0;
/// Milliseconds the body picture spans.
const DECAY_SPAN_MS: f64 = 2_000.0;
/// The deepest sweep, in semitones, fills the pitch picture.
const SWEEP_MAX: f64 = 60.0;

fn pitch(value: ValueOf<'_>) -> CurvePoints {
    fall_curve(
        value(SWEEP) / SWEEP_MAX,
        0.0,
        value(SWEEP_TIME),
        SWEEP_SPAN_MS,
    )
}

fn body(value: ValueOf<'_>) -> CurvePoints {
    fall_curve(1.0, 0.0, value(DECAY), DECAY_SPAN_MS)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Pitch sweep")
                .row([curve(pitch)])
                .params(["Pitch Sweep", "Sweep Time"]),
            SectionSpec::new("Body")
                .row([curve(body)])
                .params(["Decay"]),
            SectionSpec::new("Color").params(["Click", "Distortion"]),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
