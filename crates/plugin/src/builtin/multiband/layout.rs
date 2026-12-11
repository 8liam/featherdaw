//! The multiband dynamics editor: global settings, then one section per band.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

const BANDS: usize = 5;

fn band(index: usize) -> SectionSpec {
    let prefix = format!("Band {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Threshold"), field("Ratio"), field("Gain")])
        .params([field("Attack"), field("Release"), field("Limit")])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![
        SectionSpec::new("Input").params(["Input", "Bands"]),
        SectionSpec::new("Crossovers").prefix("Crossover ").params([
            "Crossover 1",
            "Crossover 2",
            "Crossover 3",
            "Crossover 4",
        ]),
        SectionSpec::new("Limiter").params(["Ceiling", "Limiter Release", "Lookahead"]),
    ];
    sections.extend((0..BANDS).map(band));
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
