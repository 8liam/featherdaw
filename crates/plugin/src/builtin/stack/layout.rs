//! Stack's editor: oscillators, filters, envelopes, modulation, voicing
//! with the arpeggiator, and effects, one tab each.

use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, param, slider};

const OSCILLATORS: usize = 4;
const FILTERS: usize = 2;
const ENVELOPES: usize = 4;
const LFOS: usize = 2;
const MOD_SLOTS: usize = 8;
/// Oscillator pairs that cross-modulate.
const PAIRS: [&str; 2] = ["Osc 1>2", "Osc 3>4"];

fn numbered(name: &str, index: usize) -> String {
    format!("{name} {} ", index + 1)
}

fn oscillator(index: usize) -> SectionSpec {
    let prefix = numbered("Osc", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .enable(field("On"))
        .params([field("Wave")])
        .params([
            field("Octave"),
            field("Semitone"),
            field("Fine (cents)"),
            field("Level"),
            field("Pan"),
        ])
        .params([
            field("Hyper Voices"),
            field("Hyper Detune"),
            field("Hyper Density"),
            field("Hyper Spread"),
        ])
}

fn filter(index: usize) -> SectionSpec {
    let prefix = numbered("Filter", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Type")])
        .params([
            field("Cutoff"),
            field("Resonance"),
            field("Drive"),
            field("Key Track"),
            field("Env Amount"),
        ])
}

fn envelope_section(index: usize) -> SectionSpec {
    let prefix = numbered("Env", index);
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .row([envelope(&prefix)])
        .row(
            adsr(&prefix)
                .into_iter()
                .chain([param(format!("{prefix}Curve"))]),
        )
}

fn lfo(index: usize) -> SectionSpec {
    let prefix = numbered("LFO", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Wave")])
        .params([field("Rate"), field("Sync"), field("Phase")])
}

fn mod_slot(index: usize) -> SectionSpec {
    let prefix = numbered("Mod", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Source"), field("Destination"), field("Amount")])
}

fn effect(name: &str, fields: &[&str]) -> SectionSpec {
    SectionSpec::new(name.to_owned())
        .prefix(format!("{name} "))
        .enable(format!("{name} On"))
        .params(fields.iter().map(|field| format!("{name} {field}")))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut oscillators: Vec<SectionSpec> = (0..OSCILLATORS).map(oscillator).collect();
    oscillators.push(
        PAIRS
            .iter()
            .fold(SectionSpec::new("Cross modulation"), |section, pair| {
                section.params([format!("{pair} Mode"), format!("{pair} Amount")])
            }),
    );
    let mut filters: Vec<SectionSpec> = (0..FILTERS).map(filter).collect();
    filters.push(SectionSpec::new("Routing").params(["Filter Routing"]));
    let mut modulation: Vec<SectionSpec> = (0..LFOS).map(lfo).collect();
    modulation.extend((0..MOD_SLOTS).map(mod_slot));
    let voice = vec![
        SectionSpec::new("Arpeggiator")
            .prefix("Arp ")
            .enable("Arp On")
            .params(["Arp Mode", "Arp Rate"])
            .params(["Arp Octaves", "Arp Gate", "Arp Swing"]),
        SectionSpec::new("Unison").prefix("Unison ").params([
            "Unison Voices",
            "Unison Detune (cents)",
            "Unison Width",
            "Unison Mix",
            "Unison Drift",
        ]),
        SectionSpec::new("Supersaw").params(["Hyper Curve", "Random Phase"]),
        SectionSpec::new("Voice").row([
            param("Voice Mode"),
            param("Glide"),
            param("Velocity Sensitivity"),
            slider("Level"),
        ]),
    ];
    LayoutSpec::new(LayoutWidth::Wide)
        .tab("Osc", oscillators)
        .tab("Filter", filters)
        .tab("Env", (0..ENVELOPES).map(envelope_section).collect())
        .tab("Mod", modulation)
        .tab("Voice", voice)
        .tab(
            "FX",
            vec![
                effect("Chorus", &["Rate", "Depth", "Mix"]),
                effect("Phaser", &["Rate", "Depth", "Feedback", "Mix"]),
                effect("Delay", &["Sync", "Time", "Feedback", "Ping-Pong", "Mix"]),
                effect("EQ", &["Low", "Mid", "Mid Freq", "High"]),
                effect("Reverb", &["Size", "Decay", "Damping", "Mix"]),
            ],
        )
}
