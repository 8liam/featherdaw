//! Tremolo's editor: the left and right gains over two cycles at the
//! current shape, depth and stereo phase.

use super::config::*;
use super::shape::{pan_gains, tremolo_gain, wave};
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, timeline,
};

/// The gain of `channel` (0 left, 1 right) over `PREVIEW_CYCLES` cycles,
/// full gain at the top. Auto-pan tops out at its +3 dB edge.
fn gain_picture(value: ValueOf<'_>, channel: usize) -> CurvePoints {
    let index = |id: u32, labels: &[&str]| {
        read(value, id)
            .round()
            .clamp(0.0, (labels.len() - 1) as f64) as usize
    };
    let shape = index(SHAPE, SHAPE_LABELS);
    let pan = index(MODE, MODE_LABELS) == MODE_PAN;
    let smooth = read(value, SMOOTH);
    let depth = read(value, DEPTH).clamp(DEPTH_RANGE.0, DEPTH_RANGE.1);
    let lead = if pan || channel == 0 {
        0.0
    } else {
        read(value, PHASE)
    };
    let lfo = |cycles: f64| {
        if shape == SHAPE_HOLD {
            let cycle = cycles.floor().rem_euclid(PREVIEW_HOLDS.len() as f64) as usize;
            PREVIEW_HOLDS[cycle]
        } else {
            wave(shape, cycles.rem_euclid(1.0), smooth)
        }
    };
    let top = if pan { std::f64::consts::SQRT_2 } else { 1.0 };
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let cycles = x * PREVIEW_CYCLES as f64 * (1.0 - f64::EPSILON) + lead;
            let gain = if pan {
                pan_gains(lfo(cycles), depth)[channel]
            } else {
                tremolo_gain(lfo(cycles), depth)
            };
            [x as f32, (gain / top).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

pub(super) fn left_curve(value: ValueOf<'_>) -> CurvePoints {
    gain_picture(value, 0)
}

pub(super) fn right_curve(value: ValueOf<'_>) -> CurvePoints {
    gain_picture(value, 1)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Left").row([timeline(left_curve)]),
            SectionSpec::new("Right").row([timeline(right_curve)]),
            SectionSpec::new("LFO").params([SHAPE_NAME, SMOOTH_NAME, DEPTH_NAME]),
            SectionSpec::new("Rate").params([SYNC_NAME, RATE_NAME]),
            SectionSpec::new("Stereo").params([MODE_NAME, PHASE_NAME]),
            SectionSpec::new("Output").row([meters(MeterSet::LEVELS), param(OUTPUT_NAME)]),
        ],
    )
}
