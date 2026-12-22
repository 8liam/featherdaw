//! Grit's editor: the clip curve at the body drive, with clip and punch
//! meters from the controller.

use super::config::*;
use super::grit::clip;
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, gain_meters, meters,
    shape,
};
use crate::param::ParamId;

/// Output against input (-1 to 1 each way) at the body drive and ceiling.
pub(super) fn clip_curve(value: ValueOf<'_>) -> CurvePoints {
    let read = |id: u32| value(ParamId(id)) as f32;
    let gain = db_to_lin(read(DRIVE));
    let ceiling = db_to_lin(read(CEILING));
    let shape = read(SHAPE).round().max(0.0) as usize;
    (0..CURVE_POINTS)
        .map(|index| {
            let x = index as f32 / (CURVE_POINTS - 1) as f32;
            let out = clip(shape, (x * 2.0 - 1.0) * gain, ceiling);
            [x, (0.5 + 0.5 * out).clamp(0.0, 1.0)]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Clip")
                .row([
                    shape(clip_curve),
                    gain_meters(METER_LABELS.len()),
                    meters(MeterSet::LEVELS),
                ])
                .params([SHAPE_NAME, DRIVE_NAME, CEILING_NAME]),
            SectionSpec::new("Transients").params([PUNCH_NAME, SENSITIVITY_NAME]),
            SectionSpec::new("Output").params([TONE_NAME, OUTPUT_NAME, MIX_NAME]),
        ],
    )
}
