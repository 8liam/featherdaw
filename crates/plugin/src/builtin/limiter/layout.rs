//! The limiter's editor: the ceiling curve and meters, then drive and
//! timing.

use super::config::{CEILING, GAIN, LOOKAHEAD, RELEASE};
use crate::builtin::display::{Timing, burst, read};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, slider, timeline,
    transfer, transfer_curve,
};

/// Level in, plus gain, held under the ceiling.
fn transfer_picture(value: ValueOf<'_>) -> CurvePoints {
    let (gain, ceiling) = (read(value, GAIN), read(value, CEILING));
    transfer_curve(|level| (level + gain).min(ceiling))
}

/// The gain reduction over a burst: it lands within the lookahead and
/// recovers over the release.
fn timing_picture(value: ValueOf<'_>) -> CurvePoints {
    burst(Timing {
        attack_ms: read(value, LOOKAHEAD),
        hold_ms: 0.0,
        release_ms: read(value, RELEASE),
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Transfer")
                .row([transfer(transfer_picture), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Drive").row([slider("Gain"), slider("Ceiling")]),
            SectionSpec::new("Timing")
                .row([timeline(timing_picture)])
                .params(["Release", "Lookahead"]),
        ],
    )
}
