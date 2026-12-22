//! Strand's editor: where the string is picked and how long it rings, then
//! bow, body and output.

use super::super::instrument::param_id;
use super::params::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, curve, fall_curve, slider,
};

const DECAY: ParamId = param_id(&SPECS, "Decay");
const PICK: ParamId = param_id(&SPECS, "Pick Position");
/// Milliseconds the ring picture spans.
const RING_SPAN_MS: f64 = 10_000.0;
/// Points across the string picture.
const STRING_POINTS: usize = 64;

/// The string's shape the instant it is picked: a peak at the pick point.
fn string(value: ValueOf<'_>) -> CurvePoints {
    let pick = value(PICK).clamp(f64::EPSILON, 1.0 - f64::EPSILON);
    (0..=STRING_POINTS)
        .map(|step| {
            let x = step as f64 / STRING_POINTS as f64;
            let y = if x < pick {
                x / pick
            } else {
                (1.0 - x) / (1.0 - pick)
            };
            [x as f32, y as f32]
        })
        .collect()
}

fn ring(value: ValueOf<'_>) -> CurvePoints {
    fall_curve(1.0, 0.0, value(DECAY), RING_SPAN_MS)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("String")
                .row([curve(ring)])
                .params(["Mode"])
                .params(["Decay", "Damping", "Release", "Velocity"]),
            SectionSpec::new("Pick")
                .prefix("Pick ")
                .row([curve(string)])
                .params(["Pick Position", "Pick Hardness"]),
            SectionSpec::new("Bow").prefix("Bow ").params([
                "Bow Pressure",
                "Bow Speed",
                "Bow Attack",
                "Bow Release",
            ]),
            SectionSpec::new("Body")
                .prefix("Body ")
                .params(["Body Mix", "Body Size"]),
            SectionSpec::new("Output")
                .params(["Polyphony"])
                .row([slider("Level")]),
        ],
    )
}
