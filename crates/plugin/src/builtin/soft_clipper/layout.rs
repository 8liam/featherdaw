//! The soft clipper's editor: the clipping shape and the meters, then
//! drive, curve and quality.

use super::config::{INPUT, KNEE, OUTPUT, THRESHOLD};
use super::soft_clipper::Curve;
use crate::builtin::display::read;
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, shape,
    shape_curve,
};

/// One sample in against out, through the input gain, the curve and the
/// output gain.
fn shape_picture(value: ValueOf<'_>) -> CurvePoints {
    let curve = Curve::new(read(value, THRESHOLD), read(value, KNEE));
    let input = f64::from(db_to_lin(read(value, INPUT) as f32));
    let output = f64::from(db_to_lin(read(value, OUTPUT) as f32));
    shape_curve(|x| {
        let clipped = curve.apply((x * input) as f32);
        f64::from(clipped) * output
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Shape").row([shape(shape_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Clip").row([
                param("Input"),
                param("Threshold"),
                param("Knee"),
                param("Oversampling").label("Quality"),
            ]),
            SectionSpec::new("Output").params(["Output"]),
        ],
    )
}
