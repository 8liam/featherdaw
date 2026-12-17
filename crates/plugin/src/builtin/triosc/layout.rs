//! TriOsc's editor: three oscillators, then filter, amp and voicing.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, param, slider};

const OSCILLATORS: usize = 3;

fn oscillator(index: usize) -> SectionSpec {
    let prefix = format!("Osc {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Wave")])
        .params([field("Coarse"), field("Fine (cents)"), field("Phase")])
        .params([field("Level"), field("Pan")])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections: Vec<SectionSpec> = (0..OSCILLATORS).map(oscillator).collect();
    sections.extend([
        SectionSpec::new("Filter")
            .prefix("Filter ")
            .params(["Filter Type"])
            .params([
                "Cutoff",
                "Resonance",
                "Filter Envelope Amount",
                "Filter Key Tracking",
            ])
            .row([envelope("Filter ")])
            .row(adsr("Filter ")),
        SectionSpec::new("Amp")
            .prefix("Amp ")
            .row([envelope("Amp ")])
            .row(adsr("Amp ")),
        SectionSpec::new("Pitch envelope")
            .prefix("Pitch Env ")
            .params(["Pitch Env Amount", "Pitch Env Decay", "Pitch Env Curve"]),
        SectionSpec::new("Unison").prefix("Unison ").params([
            "Unison Voices",
            "Unison Spread (cents)",
            "Unison Stereo Width",
        ]),
        SectionSpec::new("Voice").row([
            param("Voice Mode"),
            param("Glide"),
            param("Velocity Sensitivity"),
            slider("Level"),
        ]),
    ]);
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
