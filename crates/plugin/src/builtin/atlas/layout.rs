//! Atlas's editor: voicing and effects, then one tab per layer.

use super::config::ATLAS_LAYERS;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, param, slider};

fn layer(index: usize) -> Vec<SectionSpec> {
    let prefix = format!("Layer {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    vec![
        SectionSpec::new("Mix").prefix(prefix.clone()).row([
            slider(field("Volume")),
            param(field("Pan")),
            param(field("Transpose")),
            param(field("Tune")),
        ]),
        SectionSpec::new("Keys")
            .prefix(prefix.clone())
            .params([field("Key Low"), field("Key High")]),
        SectionSpec::new("Envelope")
            .prefix(prefix.clone())
            .params([field("Envelope")])
            .row([envelope(&prefix)])
            .row(adsr(&prefix)),
        SectionSpec::new("Filter")
            .prefix(prefix.clone())
            .params([field("Filter")])
            .params([field("Cutoff"), field("Resonance")]),
    ]
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let main = vec![
        SectionSpec::new("Voice").row([
            param("Voice Mode"),
            param("Polyphony"),
            param("Glide"),
            param("Bend Range"),
            slider("Level"),
        ]),
        SectionSpec::new("Chorus").prefix("Chorus ").params([
            "Chorus Mix",
            "Chorus Rate",
            "Chorus Depth",
        ]),
        SectionSpec::new("Delay").prefix("Delay ").params([
            "Delay Mix",
            "Delay Time",
            "Delay Feedback",
        ]),
        SectionSpec::new("Reverb").prefix("Reverb ").params([
            "Reverb Mix",
            "Reverb Size",
            "Reverb Decay",
        ]),
    ];
    (0..ATLAS_LAYERS).fold(
        LayoutSpec::new(LayoutWidth::Medium).tab("Main", main),
        |spec, index| spec.tab(format!("Layer {}", index + 1), layer(index)),
    )
}
