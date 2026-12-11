//! The pitch corrector's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Scale").params(["Key", "Scale", "Reference"]),
            SectionSpec::new("Correction").params(["Speed", "Humanize", "Keep formants"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
