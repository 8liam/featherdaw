//! Strand's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("String")
                .params(["Mode"])
                .params(["Decay", "Damping", "Release", "Velocity"]),
            SectionSpec::new("Pick")
                .prefix("Pick ")
                .params(["Pick Position", "Pick Hardness"]),
            SectionSpec::new("Bow").prefix("Bow ").params([
                "Bow Pressure",
                "Bow Speed",
                "Bow Attack",
                "Bow Release",
            ]),
            SectionSpec::new("Body")
                .prefix("Body ")
                .params(["Body Mix", "Body Size"]),
            SectionSpec::new("Output")
                .params(["Polyphony"])
                .row([slider("Level")]),
        ],
    )
}
