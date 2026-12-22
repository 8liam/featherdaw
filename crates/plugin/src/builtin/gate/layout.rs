//! The gate's editor: the transfer curve with the range floor, the meters,
//! then threshold, timing and the key.

use super::config::{ATTACK, HOLD, HYSTERESIS, RANGE, RELEASE, THRESHOLD};
use crate::builtin::display::{Timing, burst, read};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, timeline,
    transfer, transfer_curve,
};

/// Open above the threshold, down by the range below where it closes, with
/// the hysteresis band as a ramp between.
fn transfer_picture(value: ValueOf<'_>) -> CurvePoints {
    let (open, range) = (read(value, THRESHOLD), read(value, RANGE));
    let close = open - read(value, HYSTERESIS);
    transfer_curve(|level| {
        if level >= open {
            level
        } else if level <= close || open <= close {
            level + range
        } else {
            level + range * (open - level) / (open - close)
        }
    })
}

/// How the gate opens on a burst, holds, then closes.
fn timing_picture(value: ValueOf<'_>) -> CurvePoints {
    burst(Timing {
        attack_ms: read(value, ATTACK),
        hold_ms: read(value, HOLD),
        release_ms: read(value, RELEASE),
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Transfer")
                .row([transfer(transfer_picture), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Threshold").params(["Threshold", "Hysteresis", "Range"]),
            SectionSpec::new("Timing")
                .row([timeline(timing_picture)])
                .params(["Attack", "Hold", "Release", "Lookahead"]),
            SectionSpec::new("Sidechain").row([param("Sidechain").label("Source")]),
        ],
    )
}
