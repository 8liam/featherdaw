//! Hex FM's editor: operators, the modulation matrix, then filter and output.

use super::super::instrument::param_id;
use super::config::OPERATORS;
use super::params::SPECS;
use crate::ParamId;
use crate::layout::{
    BASIC_FILTERS, CurvePoints, FilterShape, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr,
    choice_of, curve, envelope, filter_curve, param, slider,
};

const FILTER_TYPE: ParamId = param_id(&SPECS, "Filter Type");
const CUTOFF: ParamId = param_id(&SPECS, "Filter Cutoff");
const RESONANCE: ParamId = param_id(&SPECS, "Filter Resonance");

fn response(value: ValueOf<'_>) -> CurvePoints {
    let shape = choice_of(&BASIC_FILTERS, value(FILTER_TYPE), FilterShape::Off);
    filter_curve(shape, value(CUTOFF), value(RESONANCE))
}

fn operator(number: usize) -> SectionSpec {
    let prefix = format!("Op {number} ");
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([
            field("Ratio"),
            field("Fine (cents)"),
            field("Fixed"),
            field("Fixed Freq"),
        ])
        .params([
            field("Level"),
            field("Velocity"),
            field("Ring"),
            field("Feedback"),
        ])
        .row([envelope(&prefix)])
        .row(adsr(&prefix))
}

/// The matrix row of everything that modulates operator `dest`.
fn matrix_row(dest: usize) -> SectionSpec {
    let sources = (1..=OPERATORS)
        .filter(|&source| source != dest)
        .map(|source| param(format!("Op {source} to Op {dest}")).label(format!("Op {source}")));
    SectionSpec::new(format!("Into Op {dest}")).row(sources)
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide)
        .tab("Operators", (1..=OPERATORS).map(operator).collect())
        .tab("Matrix", (1..=OPERATORS).map(matrix_row).collect())
        .tab(
            "Filter",
            vec![
                SectionSpec::new("Filter")
                    .prefix("Filter ")
                    .row([curve(response)])
                    .params([
                        "Filter Type",
                        "Filter Cutoff",
                        "Filter Resonance",
                        "Filter Key Track",
                        "Filter Env Amount",
                    ])
                    .row([envelope("Filter ")])
                    .row(adsr("Filter ")),
                SectionSpec::new("Output")
                    .params(["Polyphony"])
                    .row([slider("Level")]),
            ],
        )
}
