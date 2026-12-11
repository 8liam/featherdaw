//! The FM synth's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Operators").params([
                "Carrier Ratio",
                "Modulator Ratio",
                "FM Depth",
                "Velocity Brightness",
            ]),
            SectionSpec::new("Modulator envelope")
                .prefix("Mod ")
                .row([envelope("Mod ")])
                .row(adsr("Mod ")),
            SectionSpec::new("Amp envelope")
                .prefix("Amp ")
                .row([envelope("Amp ")])
                .row(adsr("Amp ")),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    )
}
