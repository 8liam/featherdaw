//! The soft clipper's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Clip").params(["Input", "Threshold", "Knee"]),
            SectionSpec::new("Quality").params(["Oversampling"]),
            SectionSpec::new("Output").params(["Output"]),
        ],
    )
}
