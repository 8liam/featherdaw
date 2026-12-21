//! The shimmer's editor: the decay over time, with the shifted steps that
//! ride on it, beside the meters, then the controls.

use super::config::{AMOUNT, DECAY, FREEZE, LINE_MS, PICTURE_STEP_DB, PICTURE_STEPS, SIZE};
use super::shimmer::size_scale;
use crate::builtin::display::config::DECAY_FLOOR_DB;
use crate::builtin::display::{decay, read, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, timeline,
};

/// The tail falling 60 dB over the decay time (flat while frozen), with a
/// stem for each trip through the shifter: one trip round the hall later,
/// quieter by the amount.
fn decay_picture(value: ValueOf<'_>) -> CurvePoints {
    let seconds = (read(value, DECAY) / MS_PER_SECOND).max(f64::EPSILON);
    let frozen = read(value, FREEZE) >= 0.5;
    let amount = read(value, AMOUNT);
    let trip = LINE_MS.iter().sum::<f64>() / LINE_MS.len() as f64 * size_scale(read(value, SIZE))
        / MS_PER_SECOND;
    let level = move |t: f64| {
        if frozen {
            0.0
        } else {
            DECAY_FLOOR_DB * t / seconds
        }
    };
    let steps = (1..=PICTURE_STEPS)
        .filter(|_| amount > 0.0 && !frozen)
        .map(move |step| {
            let at = trip * step as f64;
            let fall = to_db(amount.powi(step as i32)) - PICTURE_STEP_DB * step as f64;
            (at, level(at) + fall.min(0.0) + PICTURE_STEP_DB)
        });
    decay(level, steps)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Decay").row([timeline(decay_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Hall").params(["Size", "Decay", "Damping", "Freeze"]),
            SectionSpec::new("Shimmer").params(["Pitch", "Amount"]),
            SectionSpec::new("Modulation").params(["Modulation"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
