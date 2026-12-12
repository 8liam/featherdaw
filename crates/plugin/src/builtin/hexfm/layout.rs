//! Hex FM's editor: operators, the modulation matrix, then filter and output.

use super::config::OPERATORS;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, slider};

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
        .map(|source| format!("Op {source} to Op {dest}"));
    SectionSpec::new(format!("Into Op {dest}")).params(sources)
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
                    .params(["Filter Type"])
                    .params(["Filter Cutoff", "Filter Resonance", "Filter Key Track"])
                    .params(["Filter Env Amount"])
                    .row([envelope("Filter ")])
                    .row(adsr("Filter ")),
                SectionSpec::new("Output")
                    .params(["Polyphony"])
                    .row([slider("Level")]),
            ],
        )
}
