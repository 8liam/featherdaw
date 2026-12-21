//! The waveshaper's editor: the curve after the drive and output gain,
//! the meters, then the curve controls and a fader per drawn point.

use super::config::{CURVE, DRAWN, DRIVE, LINE, OUTPUT, POINT_NAMES, POINTS};
use super::waveshaper::{drawn, point_id, preset};
use crate::builtin::display::read;
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, shape,
    shape_curve, slider,
};

/// One sample in against out: the drive into the chosen curve (the drawn
/// points for Drawn), then the output gain.
fn shape_picture(value: ValueOf<'_>) -> CurvePoints {
    let kind = read(value, CURVE).round().max(0.0) as u32;
    let drive = f64::from(db_to_lin(read(value, DRIVE) as f32));
    let output = f64::from(db_to_lin(read(value, OUTPUT) as f32));
    let points: [f64; POINTS] = std::array::from_fn(|index| read(value, point_id(index)));
    shape_curve(|x| {
        let x = (x * drive).clamp(-1.0, 1.0);
        let y = match kind {
            LINE => x,
            DRAWN => drawn(&points, x),
            kind => preset(kind, x),
        };
        y.clamp(-1.0, 1.0) * output
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Curve").row([shape(shape_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Shape").params(["Curve", "Drive", "Oversample", "DC filter"]),
            SectionSpec::new("Drawn curve")
                .prefix("Point ")
                .row(POINT_NAMES.map(slider)),
            SectionSpec::new("Output").params(["Output", "Mix"]),
        ],
    )
}
