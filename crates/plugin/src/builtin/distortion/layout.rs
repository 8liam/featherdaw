//! The distortion's editor: the shaping curve after the drive, bits and
//! output, the tone filter, the meters, then the controls in groups.

use super::config::{BITS, DRIVE, FULL_BITS, OFF, OUTPUT, SHAPE, TONE};
use super::distortion::shape as shape_of;
use crate::builtin::display::{SvfKind, read, response, svf_db};
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param,
    response as response_graph, shape, shape_curve,
};

/// One sample in against out: drive, the chosen shape, the bit depth and
/// the output gain.
fn shape_picture(value: ValueOf<'_>) -> CurvePoints {
    let kind = read(value, SHAPE).round().max(0.0) as u32;
    let drive = db_to_lin(read(value, DRIVE) as f32);
    let output = f64::from(db_to_lin(read(value, OUTPUT) as f32));
    let bits = (read(value, BITS).round() as u32).clamp(1, FULL_BITS);
    let levels = (1_u32 << (bits - 1)) as f32;
    shape_curve(|x| {
        let x = x as f32;
        let mut wet = if kind == OFF {
            x
        } else {
            shape_of(kind, x * drive)
        };
        if bits < FULL_BITS {
            wet = (wet * levels).round() / levels;
        }
        f64::from(wet) * output
    })
}

/// The tone low-pass after the shaper.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let tone = read(value, TONE);
    response(|hz| svf_db(SvfKind::LowPass, tone, std::f64::consts::SQRT_2, hz))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Shape").row([shape(shape_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Drive").params(["Shape", "Drive", "Oversample"]),
            SectionSpec::new("Tone")
                .row([response_graph(tone_picture)])
                .row([
                    param("Tone"),
                    param("Bits").unit(" bit"),
                    param("Downsample").label("Decimate"),
                ]),
            SectionSpec::new("Output").params(["Output", "Mix"]),
        ],
    )
}
