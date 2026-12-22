//! The compressor's editor: the transfer curve with the live input level
//! and the meters, then the controls in groups.

use super::config::{ATTACK, KNEE, MAKEUP, RATIO, RELEASE, THRESHOLD};
use crate::builtin::display::{Timing, burst, read, soft_knee};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, timeline,
    transfer, transfer_curve,
};

/// Level in against level out, makeup included.
fn transfer_picture(value: ValueOf<'_>) -> CurvePoints {
    let (threshold, ratio) = (read(value, THRESHOLD), read(value, RATIO));
    let (knee, makeup) = (read(value, KNEE), read(value, MAKEUP));
    transfer_curve(|level| soft_knee(level, threshold, ratio, knee) + makeup)
}

/// How far the gain reduction gets over a tone burst, and how it recovers.
fn timing_picture(value: ValueOf<'_>) -> CurvePoints {
    burst(Timing {
        attack_ms: read(value, ATTACK),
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
            SectionSpec::new("Dynamics").row([
                param("Threshold"),
                param("Ratio").unit(":1"),
                param("Knee"),
            ]),
            SectionSpec::new("Timing")
                .row([timeline(timing_picture)])
                .params(["Attack", "Release", "Lookahead"]),
            SectionSpec::new("Output").params(["Makeup"]),
            SectionSpec::new("Sidechain").row([param("Sidechain").label("Source")]),
        ],
    )
}
