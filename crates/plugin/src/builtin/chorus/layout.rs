//! The chorus's editor: the swept delay of the first voice, the meters,
//! then the motion, the voice and the blend.

use super::config::{DELAY, DELAY_RANGE, DEPTH, MAX_SWING_MS};
use crate::builtin::display::{read, sweep};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, timeline,
};

/// The first voice's delay over two LFO cycles, from 0 to the longest the
/// chorus reaches.
fn sweep_picture(value: ValueOf<'_>) -> CurvePoints {
    let delay = read(value, DELAY);
    let swing = (read(value, DEPTH) * MAX_SWING_MS)
        .min(delay - 1.0)
        .max(0.0);
    sweep(delay, swing, DELAY_RANGE.1 + MAX_SWING_MS)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Sweep").row([timeline(sweep_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Motion").params(["Rate", "Depth"]),
            SectionSpec::new("Voice").params(["Delay", "Spread"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
