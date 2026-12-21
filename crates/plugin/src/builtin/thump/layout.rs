//! Thump's editor: the body's cycle, the pitch drop and the level over a
//! hit, each drawn beside its controls.

use super::super::instrument::param_id;
use super::params::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, WaveShape, curve, cycle,
    fall_curve, slider, wave,
};

const SHAPE: ParamId = param_id(&SPECS, "Shape");
const DRIVE: ParamId = param_id(&SPECS, "Drive");
const DROP: ParamId = param_id(&SPECS, "Drop");
const DROP_TIME: ParamId = param_id(&SPECS, "Drop Time");
const HOLD: ParamId = param_id(&SPECS, "Hold");
const DECAY: ParamId = param_id(&SPECS, "Decay");
/// The deepest drop, in semitones, fills its picture.
const DROP_MAX: f64 = 36.0;
/// Milliseconds the drop picture spans, the longest drop time.
const DROP_SPAN_MS: f64 = 200.0;
/// Milliseconds the level picture spans.
const LEVEL_SPAN_MS: f64 = 4_000.0;

/// Sine blended toward triangle by Shape, then driven, as the voice does.
fn body(value: ValueOf<'_>) -> CurvePoints {
    let shape = value(SHAPE).clamp(0.0, 1.0);
    let gain = 10f64.powf(value(DRIVE) / 20.0).max(f64::EPSILON);
    let norm = 1.0 / gain.tanh();
    cycle(|x| {
        let raw = WaveShape::Sine.at(x) * (1.0 - shape) + WaveShape::Triangle.at(x) * shape;
        (raw * gain).tanh() * norm
    })
}

fn drop(value: ValueOf<'_>) -> CurvePoints {
    fall_curve(value(DROP) / DROP_MAX, 0.0, value(DROP_TIME), DROP_SPAN_MS)
}

fn level(value: ValueOf<'_>) -> CurvePoints {
    fall_curve(1.0, value(HOLD), value(DECAY), LEVEL_SPAN_MS)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Oscillator")
                .row([wave(body)])
                .params(["Tune", "Body", "Shape"]),
            SectionSpec::new("Pitch").row([curve(drop)]).params([
                "Drop",
                "Drop Time",
                "Glide",
                "Glide Mode",
            ]),
            SectionSpec::new("Envelope")
                .row([curve(level)])
                .params(["Hold", "Decay", "Release"]),
            SectionSpec::new("Color").params(["Drive", "Tone"]),
            SectionSpec::new("Kick").prefix("Kick ").params([
                "Kick Level",
                "Kick Punch",
                "Kick Offset",
                "Kick Pitch",
            ]),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
