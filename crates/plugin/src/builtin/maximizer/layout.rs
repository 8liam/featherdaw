//! The loudness maximizer's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Loudness")
                .params(["Style"])
                .params(["Amount"]),
            SectionSpec::new("Output").params(["Ceiling"]),
        ],
    )
}
