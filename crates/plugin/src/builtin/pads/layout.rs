//! The drum pads editor: kit settings, then the pads four to a tab, each
//! with its envelope.

use super::config::PAD_COUNT;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope};

const PADS_PER_TAB: usize = 4;

fn pad(index: usize) -> SectionSpec {
    let prefix = format!("Pad {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([
            field("Key"),
            field("Tune"),
            field("Gain"),
            field("Pan"),
            field("Choke Group"),
        ])
        .row([envelope(&prefix)])
        .row(adsr(&prefix))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![SectionSpec::new("Kit").params(["One Shot", "Level"])];
    (0..PAD_COUNT).step_by(PADS_PER_TAB).fold(
        LayoutSpec::new(LayoutWidth::Wide).tab("Main", main),
        |spec, first| {
            let last = (first + PADS_PER_TAB).min(PAD_COUNT);
            spec.tab(
                format!("Pads {}-{last}", first + 1),
                (first..last).map(pad).collect(),
            )
        },
    )
}
