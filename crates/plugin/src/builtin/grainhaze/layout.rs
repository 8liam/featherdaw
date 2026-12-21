//! Grain Haze's editor: the grain window over its length, then buffer,
//! grain, pitch and output controls.

use super::config::WINDOW;
use crate::builtin::display::config::TIME_POINTS;
use crate::builtin::display::read;
use crate::builtin::grain::window;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, timeline,
};

/// The loudness of one grain from its start to its end.
fn window_picture(value: ValueOf<'_>) -> CurvePoints {
    let shape = read(value, WINDOW).round().max(0.0) as usize;
    (0..=TIME_POINTS)
        .map(|step| {
            let x = step as f64 / TIME_POINTS as f64;
            [x as f32, window(shape, x).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Grain").row([timeline(window_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Buffer").params(["Buffer", "Freeze", "Feedback", "Position Spread"]),
            SectionSpec::new("Grains").params(["Grain Size", "Density", "Window", "Reverse"]),
            SectionSpec::new("Pitch").params(["Pitch", "Random Pitch", "Scale Lock"]),
            SectionSpec::new("Output").params(["Stereo Spread", "Mix"]),
        ],
    )
}
