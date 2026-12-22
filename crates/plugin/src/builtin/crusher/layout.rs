//! The crusher's editor: a test tone after the hold and the bit depth, the
//! meters, then resolution, texture and output.

use super::config::{BITS, PICTURE_CYCLES, PICTURE_POINTS, PICTURE_TONE_HZ, RATE};
use crate::builtin::display::config::PREVIEW_RATE;
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, timeline,
};

/// Two cycles of a sine held at the reduced rate and rounded to the bit
/// depth, as the crusher does it before smoothing.
fn steps_picture(value: ValueOf<'_>) -> CurvePoints {
    let levels = 2.0_f64.powf(read(value, BITS) - 1.0);
    let period = (PREVIEW_RATE / read(value, RATE).max(1.0)).max(1.0);
    let span = PICTURE_CYCLES / PICTURE_TONE_HZ * PREVIEW_RATE;
    (0..=PICTURE_POINTS)
        .map(|step| {
            let x = step as f64 / PICTURE_POINTS as f64;
            let held = (x * span / period).floor() * period;
            let tone = (std::f64::consts::TAU * PICTURE_TONE_HZ * held / PREVIEW_RATE).sin();
            let crushed = (tone * levels).round() / levels;
            [x as f32, ((crushed.clamp(-1.0, 1.0) + 1.0) / 2.0) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Steps").row([timeline(steps_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Resolution").row([param("Bits").unit(" bit"), param("Rate")]),
            SectionSpec::new("Texture").params(["Dither", "Jitter", "Smooth"]),
            SectionSpec::new("Output").params(["Output", "Mix"]),
        ],
    )
}
