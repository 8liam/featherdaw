//! Grain Cloud's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Source").params([
                "Root Key (MIDI)",
                "Position",
                "Position Spread",
                "Scan",
            ]),
            SectionSpec::new("Grains").params(["Grain Size", "Density", "Spray", "Window"]),
            SectionSpec::new("Pitch").params(["Pitch", "Pitch Spread", "Reverse", "Stereo Spread"]),
            SectionSpec::new("Envelope")
                .row([envelope("")])
                .row(adsr("")),
            SectionSpec::new("Output")
                .params(["Polyphony"])
                .row([slider("Level")]),
        ],
    )
}
