//! Grain Haze's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Buffer").params(["Buffer", "Freeze", "Feedback", "Position Spread"]),
            SectionSpec::new("Grains").params(["Grain Size", "Density", "Window", "Reverse"]),
            SectionSpec::new("Pitch").params(["Pitch", "Random Pitch", "Scale Lock"]),
            SectionSpec::new("Output").params(["Stereo Spread", "Mix"]),
        ],
    )
}
