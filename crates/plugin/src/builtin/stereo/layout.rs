//! The stereo tool's editor: the width across the spectrum, the
//! correlation and width meters, then the controls in groups.

use super::config::{HIGH_WIDTH, LOW_WIDTH, MONO_BELOW, WIDTH, WIDTH_RANGE, WIDTH_SPLIT};
use crate::builtin::display::config::TIME_POINTS;
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, response,
    response_hz,
};

/// Side level against frequency: the overall width times the band width
/// below or above the split, none under the mono bass corner. Half height
/// is the source's own width.
fn width_picture(value: ValueOf<'_>) -> CurvePoints {
    let width = read(value, WIDTH);
    let (low, high) = (read(value, LOW_WIDTH), read(value, HIGH_WIDTH));
    let (split, mono) = (read(value, WIDTH_SPLIT), read(value, MONO_BELOW));
    (0..=TIME_POINTS)
        .map(|step| {
            let x = step as f64 / TIME_POINTS as f64;
            let hz = response_hz(x);
            let band = if hz < split { low } else { high };
            let side = if hz < mono { 0.0 } else { width * band };
            [x as f32, (side / WIDTH_RANGE.1).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Image").row([response(width_picture), meters(MeterSet::STEREO)]),
            SectionSpec::new("Width").params(["Width", "Low width", "High width", "Width split"]),
            SectionSpec::new("Mid/side").params(["Mid gain", "Side gain"]),
            SectionSpec::new("Placement").params(["Pan", "Haas delay", "Mono below"]),
            SectionSpec::new("Pan LFO").prefix("Pan LFO ").params([
                "Pan LFO depth",
                "Pan LFO rate",
                "Pan LFO sync",
            ]),
            SectionSpec::new("Polarity").params(["Invert left", "Invert right"]),
            SectionSpec::new("Output").params(["Output"]),
        ],
    )
}
