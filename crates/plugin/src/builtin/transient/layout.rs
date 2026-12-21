//! The transient shaper's editor: a hit before and after shaping, the
//! meters, then the shape, the band and the output.

use super::config::{
    ATTACK, HIT_ATTACK_MS, HIT_DECAY_MS, HIT_ONSET_MS, HIT_SPAN_MS, HIT_START, HIT_TOP_GAIN,
    SUSTAIN,
};
use crate::builtin::display::config::TIME_POINTS;
use crate::builtin::display::read;
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, timeline,
};

/// The level of a drum-like hit with the attack gain on its onset and the
/// sustain gain on its tail.
fn hit_picture(value: ValueOf<'_>) -> CurvePoints {
    let (attack, sustain) = (read(value, ATTACK), read(value, SUSTAIN));
    (0..=TIME_POINTS)
        .map(|step| {
            let x = step as f64 / TIME_POINTS as f64;
            let t = (x - HIT_START) * HIT_SPAN_MS;
            if t < 0.0 {
                return [x as f32, 0.0];
            }
            let level = (1.0 - (-t / HIT_ONSET_MS).exp()) * (-t / HIT_DECAY_MS).exp();
            let onset = (-t / HIT_ATTACK_MS).exp();
            let gain_db = attack * onset + sustain * (1.0 - onset);
            let y = level * f64::from(db_to_lin(gain_db as f32)) / HIT_TOP_GAIN;
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Hit").row([timeline(hit_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Shape").params(["Attack", "Sustain", "Sensitivity"]),
            SectionSpec::new("Band").params(["Band", "Split"]),
            SectionSpec::new("Output").params(["Drive", "Output"]),
        ],
    )
}
