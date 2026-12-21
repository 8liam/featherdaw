//! The flanger's editor: the swept delay and the comb it makes at rest,
//! the meters, then the motion, the comb and the blend.

use realfft::num_complex::Complex64;

use super::config::{DELAY, DELAY_RANGE, DEPTH, FEEDBACK, MAX_SWEEP, MIX};
use crate::builtin::display::{read, response, sweep, to_db};
use crate::builtin::dsp::MS_PER_SECOND;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters,
    response as response_graph, timeline,
};

/// The delay over two LFO cycles, from 0 to the longest it reaches.
fn sweep_picture(value: ValueOf<'_>) -> CurvePoints {
    let delay = read(value, DELAY);
    sweep(
        delay,
        delay * read(value, DEPTH) * MAX_SWEEP,
        DELAY_RANGE.1 * (1.0 + MAX_SWEEP),
    )
}

/// The comb at the centre delay: dry plus the fed-back delayed signal.
fn comb_picture(value: ValueOf<'_>) -> CurvePoints {
    let seconds = read(value, DELAY) / MS_PER_SECOND;
    let (feedback, mix) = (read(value, FEEDBACK), read(value, MIX));
    response(|hz| {
        let delayed = Complex64::from_polar(1.0, -std::f64::consts::TAU * hz * seconds);
        let wet = delayed / (Complex64::new(1.0, 0.0) - delayed * feedback);
        to_db((wet * mix + (1.0 - mix)).norm())
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Sweep").row([timeline(sweep_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Comb")
                .row([response_graph(comb_picture)])
                .params(["Delay", "Feedback"]),
            SectionSpec::new("Motion").params(["Rate", "Depth", "Spread"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
