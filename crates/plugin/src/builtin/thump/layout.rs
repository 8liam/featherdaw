//! Thump's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Oscillator").params(["Tune", "Body", "Shape"]),
            SectionSpec::new("Pitch").params(["Drop", "Drop Time", "Glide", "Glide Mode"]),
            SectionSpec::new("Envelope").params(["Hold", "Decay", "Release"]),
            SectionSpec::new("Color").params(["Drive", "Tone"]),
            SectionSpec::new("Kick").prefix("Kick ").params([
                "Kick Level",
                "Kick Punch",
                "Kick Offset",
                "Kick Pitch",
            ]),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
