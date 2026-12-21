//! The phaser's editor: the notches the all-pass chain cuts at the centre
//! frequency, the meters, then the motion, the chain and the blend.

use realfft::num_complex::Complex64;

use super::config::{CENTRE, FEEDBACK, MIX, STAGE_COUNTS, STAGES};
use crate::builtin::display::config::PREVIEW_RATE;
use crate::builtin::display::{read, response, to_db};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph,
};

/// The response at rest: dry plus the all-pass chain with its feedback.
fn notch_picture(value: ValueOf<'_>) -> CurvePoints {
    let last = (STAGE_COUNTS.len() - 1) as f64;
    let stages = STAGE_COUNTS[read(value, STAGES).round().clamp(0.0, last) as usize];
    let (feedback, mix) = (read(value, FEEDBACK), read(value, MIX));
    let tan = (std::f64::consts::PI * read(value, CENTRE) / PREVIEW_RATE).tan();
    let coef = (tan - 1.0) / (tan + 1.0);
    response(|hz| {
        let z = Complex64::from_polar(1.0, -std::f64::consts::TAU * hz / PREVIEW_RATE);
        let stage = (z + coef) / (z * coef + 1.0);
        let chain = stage.powu(stages as u32);
        let wet = chain / (Complex64::new(1.0, 0.0) - chain * feedback);
        to_db((wet * mix + (1.0 - mix)).norm())
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Notches")
                .row([response_graph(notch_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Motion").params(["Rate", "Depth", "Spread"]),
            SectionSpec::new("Chain").params(["Centre", "Stages", "Feedback"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
