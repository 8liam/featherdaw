//! The basic synth's editor.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, slider};

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Oscillator").params(["Wave"]),
            SectionSpec::new("Filter").params(["Cutoff", "Resonance"]),
            SectionSpec::new("Envelope")
                .row([envelope("")])
                .row(adsr("")),
            SectionSpec::new("Output").row([slider("Gain")]),
        ],
    )
}
