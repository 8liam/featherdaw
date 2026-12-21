//! The de-esser's editor: where the reduction lands at full range, the
//! meters, then the detector and the output.

use super::config::{FREQUENCY, MODE, MODE_WIDE, PICTURE_RANGE_DB, RANGE};
use crate::builtin::display::config::{DB_PER_DECADE, PREVIEW_RATE};
use crate::builtin::display::{read, to_db};
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, response,
    response_curve,
};

/// The gain across frequency with the whole range taken off: a dip above
/// the frequency in Split mode (phase left out), a flat drop in Wide.
fn reduction_picture(value: ValueOf<'_>) -> CurvePoints {
    let range = read(value, RANGE);
    let wide = read(value, MODE).round() as usize == MODE_WIDE;
    let low = Coeffs::butterworth_low_pass(read(value, FREQUENCY), PREVIEW_RATE);
    let cut = 1.0 - 10.0_f64.powf(-range / DB_PER_DECADE);
    response_curve(PICTURE_RANGE_DB, |hz| {
        if wide {
            -range
        } else {
            let low = low.magnitude(hz, PREVIEW_RATE).powi(2);
            to_db(1.0 - cut * (1.0 - low))
        }
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Sibilance")
                .row([response(reduction_picture), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Detector").params(["Frequency", "Threshold", "Release"]),
            SectionSpec::new("Reduction").params(["Range", "Mode", "Listen"]),
        ],
    )
}
