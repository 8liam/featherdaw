//! The tuner's editor. The reading itself comes from the controller.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Tuning").params(["Reference"])],
    )
}
