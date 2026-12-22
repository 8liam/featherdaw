//! The FM synth's editor: the operator pair with the cycle it makes, then
//! both envelopes.

use std::f64::consts::TAU;

use super::super::instrument::param_id;
use super::SPECS;
use crate::ParamId;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, cycle, envelope, slider, wave,
};

const CARRIER: ParamId = param_id(&SPECS, "Carrier Ratio");
const MODULATOR: ParamId = param_id(&SPECS, "Modulator Ratio");
const DEPTH: ParamId = param_id(&SPECS, "FM Depth");

/// One cycle of the note: the carrier phase-modulated by the modulator at
/// full depth, as at the top of the modulator envelope.
fn operators(value: ValueOf<'_>) -> CurvePoints {
    let (carrier, modulator, depth) = (value(CARRIER), value(MODULATOR), value(DEPTH));
    cycle(|x| (TAU * carrier * x + depth * (TAU * modulator * x).sin()).sin())
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Operators")
                .row([wave(operators)])
                .params(["Carrier Ratio", "Modulator Ratio"])
                .params(["FM Depth", "Velocity Brightness"]),
            SectionSpec::new("Modulator envelope")
                .prefix("Mod ")
                .row([envelope("Mod ")])
                .row(adsr("Mod ")),
            SectionSpec::new("Amp envelope")
                .prefix("Amp ")
                .row([envelope("Amp ")])
                .row(adsr("Amp ")),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
