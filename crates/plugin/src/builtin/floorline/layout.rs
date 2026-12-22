//! Floorline's editor: the band split and the drive shape up top, then the
//! sub, drive and output controls.

use super::config::{BIAS, DRIVE, HIGH_LEVEL, SHAPE, SPLIT, SUB_LEVEL};
use super::floorline::Shaper;
use crate::builtin::display::{band_split, read};
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, response,
    shape, shape_curve,
};

/// The two bands: the clean sub under the split, the driven highs above.
fn split_picture(value: ValueOf<'_>) -> CurvePoints {
    band_split(
        &[read(value, SPLIT)],
        &[read(value, SUB_LEVEL), read(value, HIGH_LEVEL)],
    )
}

/// One sample in against out through the drive and the chosen shape.
fn shape_picture(value: ValueOf<'_>) -> CurvePoints {
    let shaper = Shaper::new(
        read(value, SHAPE).round().max(0.0) as u32,
        db_to_lin(read(value, DRIVE) as f32),
        read(value, BIAS) as f32,
    );
    shape_curve(|x| f64::from(shaper.apply(x as f32)))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Bands and drive").row([
                response(split_picture),
                shape(shape_picture),
                meters(MeterSet::LEVELS),
            ]),
            SectionSpec::new("Sub").params(["Split", "Mono sub", "Sub level"]),
            SectionSpec::new("Drive").params(["Drive", "Shape", "Bias", "Tone", "Width"]),
            SectionSpec::new("Output").row([
                param("Oversampling").label("Quality"),
                param("High level"),
                param("Output"),
                param("Mix"),
            ]),
        ],
    )
}
