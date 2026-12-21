//! The loudness maximizer's editor: the overall loudness curve and the
//! meters, then the one knob, the style and the ceiling.

use super::config::{AMOUNT, BANDS, CEILING, MAKEUP_SHARE, PICTURE_KNEE_DB, STYLE, STYLES};
use crate::builtin::display::{read, soft_knee};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, slider, transfer,
    transfer_curve,
};

/// The style's drive and average band compression at the amount, under the
/// ceiling. The bands move with the program, so this is the broad shape.
fn transfer_picture(value: ValueOf<'_>) -> CurvePoints {
    let amount = read(value, AMOUNT);
    let last = (STYLES.len() - 1) as f64;
    let style = &STYLES[read(value, STYLE).round().clamp(0.0, last) as usize];
    let ceiling = read(value, CEILING);
    let drive = f64::from(style.drive_db) * amount;
    let mean =
        |values: [f32; BANDS]| values.iter().map(|v| f64::from(*v)).sum::<f64>() / BANDS as f64;
    let threshold = mean(style.threshold_db) * amount;
    let ratio = 1.0 + (mean(style.ratio) - 1.0) * amount;
    let makeup = -threshold * (1.0 - 1.0 / ratio) * f64::from(MAKEUP_SHARE);
    transfer_curve(|level| {
        (soft_knee(level + drive, threshold, ratio, PICTURE_KNEE_DB) + makeup).min(ceiling)
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Loudness")
                .row([transfer(transfer_picture), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Amount")
                .params(["Amount"])
                .params(["Style"]),
            SectionSpec::new("Output").row([slider("Ceiling")]),
        ],
    )
}
