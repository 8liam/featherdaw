//! Tape's editor: the saturation curve over the drive and bias knobs.

use super::config::*;
use super::tape::transfer;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, shape,
};
use crate::param::ParamId;

/// The transfer curve at the current drive and bias: input -1 to 1 along
/// `x`, output along `y`, scaled so the loudest output touches the frame.
pub(super) fn transfer_curve(value: ValueOf<'_>) -> CurvePoints {
    let drive = value(ParamId(DRIVE)) as f32;
    let bias = value(ParamId(BIAS)) as f32;
    let at = |index: usize| index as f32 / (CURVE_POINTS - 1) as f32;
    let outputs: Vec<f32> = (0..CURVE_POINTS)
        .map(|index| transfer(at(index) * 2.0 - 1.0, drive, bias))
        .collect();
    let loudest = outputs
        .iter()
        .fold(0.0_f32, |loudest, out| loudest.max(out.abs()))
        .max(f32::EPSILON);
    outputs
        .iter()
        .enumerate()
        .map(|(index, out)| [at(index), (0.5 + 0.5 * out / loudest).clamp(0.0, 1.0)])
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Saturation")
                .row([shape(transfer_curve), meters(MeterSet::LEVELS)])
                .params([DRIVE_NAME, BIAS_NAME]),
            SectionSpec::new("Transport").params([WOW_NAME, FLUTTER_NAME, HISS_NAME]),
            SectionSpec::new("Tone").params([BUMP_NAME, BUMP_FREQ_NAME, ROLL_OFF_NAME]),
            SectionSpec::new("Output").params([OUTPUT_NAME, MIX_NAME]),
        ],
    )
}
