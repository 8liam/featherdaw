//! Editors of the visualizer effects. Their live display sits above the
//! layout, so the layout only groups the display settings.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

/// The visualizer: scope and meter settings.
pub(in crate::builtin) fn visualizer_layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Scope").params(["Scope time"]),
            SectionSpec::new("Meters").params(["Meter release", "Range"]),
        ],
    )
}

/// The spectrum analyzer: analysis and meter settings.
pub(in crate::builtin) fn spectrum_layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Analyzer").params(["Range", "Tilt", "Speed"]),
            SectionSpec::new("Meters").params(["Meter release"]),
        ],
    )
}
