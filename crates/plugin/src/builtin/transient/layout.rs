//! The transient shaper's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Shape").params(["Attack", "Sustain", "Sensitivity"]),
            SectionSpec::new("Output").params(["Output"]),
        ],
    )
}
