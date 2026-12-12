//! The stereo tool's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Width").params(["Width", "Low width", "High width", "Width split"]),
            SectionSpec::new("Mid/side").params(["Mid gain", "Side gain"]),
            SectionSpec::new("Image").params(["Pan", "Haas delay", "Mono below"]),
            SectionSpec::new("Pan LFO").prefix("Pan LFO ").params([
                "Pan LFO depth",
                "Pan LFO rate",
                "Pan LFO sync",
            ]),
            SectionSpec::new("Polarity").params(["Invert left", "Invert right"]),
            SectionSpec::new("Output").params(["Output"]),
        ],
    )
}
