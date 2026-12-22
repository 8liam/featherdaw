//! Undertow's editor: the tone the tape leaves, beside the meters, then the
//! macros and the tape's parts.

use super::config::{
    AGE, AGE_CUTOFF_HZ, AGE_HEAD_BUMP_DB, HEAD_BUMP, HEAD_BUMP_HZ, HEAD_BUMP_Q, HEAD_BUMP_RANGE,
    LOW_PASS_Q, SUBMERGE, SUBMERGE_CUTOFF_HZ, SUBMERGE_Q, TONE,
};
use super::undertow::sweep_down;
use crate::builtin::display::config::PREVIEW_RATE;
use crate::builtin::display::{read, response, to_db};
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param,
    response as response_graph,
};

/// The low-pass the tone, Age and Submerge close, and the head bump.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let age = read(value, AGE);
    let submerge = read(value, SUBMERGE);
    let cutoff = read(value, TONE)
        .min(sweep_down(AGE_CUTOFF_HZ, age))
        .min(sweep_down(SUBMERGE_CUTOFF_HZ, submerge));
    let low = Coeffs::low_pass(cutoff, LOW_PASS_Q + submerge * SUBMERGE_Q, PREVIEW_RATE);
    let bump_db = (read(value, HEAD_BUMP) + age * AGE_HEAD_BUMP_DB).min(HEAD_BUMP_RANGE.1);
    let bump = Coeffs::peaking(HEAD_BUMP_HZ, HEAD_BUMP_Q, bump_db, PREVIEW_RATE);
    response(|hz| to_db(low.magnitude(hz, PREVIEW_RATE) * bump.magnitude(hz, PREVIEW_RATE)))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Tone").row([response_graph(tone_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Macros").params(["Age", "Submerge"]),
            SectionSpec::new("Motion").params(["Wow", "Wow rate", "Flutter", "Flutter rate"]),
            SectionSpec::new("Tape").params(["Saturation", "Head bump", "Hiss", "Crackle"]),
            SectionSpec::new("Lo-fi").row([
                param("Tone"),
                param("Bits").unit(" bit"),
                param("Rate"),
            ]),
            SectionSpec::new("Output").params(["Output", "Mix"]),
        ],
    )
}
