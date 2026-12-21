//! The rider's editor: the gain curve (level out against level in, with
//! the live input level), the meters, then the controls.

use super::config::{GATE, OUTPUT, RANGE, TARGET};
use super::rider::ride_db;
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, transfer,
    transfer_curve,
};

/// Where each input level ends up once the rider has settled: flat at the
/// target inside the range, parallel to unity outside it, untouched under
/// the gate.
fn gain_picture(value: ValueOf<'_>) -> CurvePoints {
    let (target, range) = (read(value, TARGET), read(value, RANGE));
    let (gate, output) = (read(value, GATE), read(value, OUTPUT));
    transfer_curve(|level| level + ride_db(level, target, range, gate).unwrap_or(0.0) + output)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Gain curve")
                .row([transfer(gain_picture), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Ride").params(["Target", "Range", "Speed"]),
            SectionSpec::new("Output").params(["Gate", "Output"]),
        ],
    )
}
