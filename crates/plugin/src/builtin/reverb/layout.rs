//! The reverb's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Room").params(["Size", "Decay", "Damping"]),
            SectionSpec::new("Space").params(["Predelay", "Width"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
