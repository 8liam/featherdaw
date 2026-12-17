//! Floorline's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Sub").params(["Split", "Mono sub", "Sub level"]),
            SectionSpec::new("Drive").params(["Drive", "Shape", "Bias", "Tone", "Width"]),
            SectionSpec::new("Output").params(["High level", "Mix", "Output", "Oversampling"]),
        ],
    )
}
