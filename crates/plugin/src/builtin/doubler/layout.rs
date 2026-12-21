//! The doubler's editor: each voice as a stem at its delay, left voices up
//! from the floor and right ones down from the top, then the meters and the
//! controls.

use super::config::{DELAY, DELAY_RANGE, DELAY_SPREAD, MIX, PANS, PICTURE_SPAN, VOICES, WIDTH};
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, taps,
};

/// Input and output peaks with the output's correlation and width.
const DOUBLER_METERS: MeterSet = MeterSet {
    stereo: true,
    ..MeterSet::LEVELS
};

fn voices_picture(value: ValueOf<'_>) -> CurvePoints {
    let voices = read(value, VOICES).round().max(0.0) as usize;
    let (delay, width, mix) = (read(value, DELAY), read(value, WIDTH), read(value, MIX));
    let longest = DELAY_RANGE.1 * DELAY_SPREAD.iter().copied().fold(0.0, f64::max);
    let span = longest * PICTURE_SPAN;
    let mut points = Vec::new();
    for (spread, pan) in DELAY_SPREAD.iter().zip(PANS).take(voices) {
        let x = (delay * spread / span).clamp(0.0, 1.0) as f32;
        let pan = f64::from(pan) * width;
        // Centred voices reach halfway from both edges.
        let left = (mix * (1.0 - pan) / 2.0).clamp(0.0, 1.0) as f32;
        let right = (mix * (1.0 + pan) / 2.0).clamp(0.0, 1.0) as f32;
        points.extend([[x, 0.0], [x, left], [x, 1.0], [x, 1.0 - right]]);
    }
    points
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Voices").row([taps(voices_picture), meters(DOUBLER_METERS)]),
            SectionSpec::new("Doubles").params(["Voices", "Delay", "Variation"]),
            SectionSpec::new("Output").params(["Width", "Low cut", "Mix"]),
        ],
    )
}
