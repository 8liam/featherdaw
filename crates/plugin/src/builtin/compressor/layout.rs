//! The compressor's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Dynamics").params(["Threshold", "Ratio", "Knee"]),
            SectionSpec::new("Timing").params(["Attack", "Release", "Lookahead"]),
            SectionSpec::new("Output").row([slider("Makeup")]),
            SectionSpec::new("Sidechain").params(["Sidechain"]),
        ],
    )
}
