//! Dust Deck's editor: the tone the tape speed and wear leave, beside the
//! meters, then motion, tape, vinyl and output controls.

use super::config::{
    HEAD_BUMP, HEAD_BUMP_Q, HEAD_BUMP_RANGE, ROLLOFF_Q, SPEED_BUMP_HZ, SPEED_CUTOFF_HZ, TAPE_SPEED,
    WEAR, WEAR_CUTOFF_HZ, WEAR_HEAD_BUMP_DB,
};
use crate::builtin::display::config::PREVIEW_RATE;
use crate::builtin::display::{read, response, to_db};
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph,
};

/// The high roll-off and head bump of the chosen tape speed, worn.
fn tone_picture(value: ValueOf<'_>) -> CurvePoints {
    let last = SPEED_CUTOFF_HZ.len() - 1;
    let speed = (read(value, TAPE_SPEED).round().max(0.0) as usize).min(last);
    let wear = read(value, WEAR).clamp(0.0, 1.0);
    let corner = SPEED_CUTOFF_HZ[speed];
    let cutoff = corner * (WEAR_CUTOFF_HZ / corner).powf(wear);
    let rolloff = Coeffs::low_pass(cutoff, ROLLOFF_Q, PREVIEW_RATE);
    let bump_db = (read(value, HEAD_BUMP) + wear * WEAR_HEAD_BUMP_DB).min(HEAD_BUMP_RANGE.1);
    let bump = Coeffs::peaking(SPEED_BUMP_HZ[speed], HEAD_BUMP_Q, bump_db, PREVIEW_RATE);
    response(|hz| to_db(rolloff.magnitude(hz, PREVIEW_RATE) * bump.magnitude(hz, PREVIEW_RATE)))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Tone").row([response_graph(tone_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Motion").params([
                "Wow",
                "Wow rate",
                "Flutter",
                "Flutter rate",
                "Stereo wobble",
            ]),
            SectionSpec::new("Tape").params(["Tape speed", "Saturation", "Head bump", "Hiss"]),
            SectionSpec::new("Vinyl").params([
                "Crackle",
                "Crackle density",
                "Dust",
                "Pops",
                "Rumble",
            ]),
            SectionSpec::new("Output").params(["Wear", "Output", "Mix"]),
        ],
    )
}
