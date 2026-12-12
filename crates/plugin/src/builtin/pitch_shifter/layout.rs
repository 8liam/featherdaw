//! The pitch shifter's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Pitch").params(["Pitch", "Fine", "Window"]),
            SectionSpec::new("Formant")
                .enable("Keep formants")
                .params(["Formant"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
