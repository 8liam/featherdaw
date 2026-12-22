//! Prism's editor: oscillators, filters, envelopes, LFOs, macros, the
//! modulation matrix and effects, one tab each.

use super::config::{ENVELOPES, LFOS, MACROS, MOD_SLOTS};
use crate::layout::{
    EditorAccent, LayoutSpec, LayoutWidth, SectionSpec, adsr, envelope, param, slider,
};

const OSCILLATOR_NAMES: [&str; 3] = ["A", "B", "C"];
/// Name prefix and section title of each filter.
const FILTER_NAMES: [(&str, &str); 2] = [("F1", "Filter 1"), ("F2", "Filter 2")];
/// Envelope 1 is the amplitude; the rest are numbered.
const AMP_PREFIX: &str = "Amp";

fn oscillator(name: &str) -> SectionSpec {
    let field = |field: &str| format!("{name} {field}");
    SectionSpec::new(format!("Osc {name}"))
        .prefix(format!("{name} "))
        .enable(field("On"))
        .params([field("Table"), field("Warp Mode")])
        .params([
            field("Position"),
            field("Warp"),
            field("Level"),
            field("Pan"),
        ])
        .params([field("Octave"), field("Semi"), field("Fine (cents)")])
        .params([
            field("Unison"),
            field("Detune"),
            field("Blend"),
            field("Spread"),
            field("Detune Curve"),
            field("Detune Range (cents)"),
        ])
        .params([field("Phase"), field("Random Phase"), field("Route")])
}

fn filter((name, title): (&str, &str)) -> SectionSpec {
    let field = |field: &str| format!("{name} {field}");
    SectionSpec::new(title.to_owned())
        .prefix(format!("{name} "))
        .enable(field("On"))
        .params([field("Type")])
        .params([
            field("Cutoff"),
            field("Resonance"),
            field("Drive"),
            field("Key Track"),
        ])
        .params([field("Mix"), field("Pan"), field("Fat")])
}

fn envelope_section(index: usize) -> SectionSpec {
    let prefix = if index == 0 {
        format!("{AMP_PREFIX} ")
    } else {
        format!("Env {} ", index + 1)
    };
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .row([envelope(&prefix)])
        .row(adsr(&prefix))
        .params([
            field("Hold"),
            field("Attack Curve"),
            field("Decay Curve"),
            field("Release Curve"),
        ])
}

fn lfo(index: usize) -> SectionSpec {
    let prefix = format!("LFO {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Shape"), field("Division")])
        .params([field("Rate"), field("Sync"), field("Retrigger")])
        .params([
            field("Mode"),
            field("Rise"),
            field("Delay"),
            field("Smooth"),
            field("Phase"),
        ])
}

fn mod_slot(index: usize) -> SectionSpec {
    let prefix = format!("Mod {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Source"), field("Destination"), field("Amount")])
        .params([field("Aux Source"), field("Curve"), field("Bipolar")])
}

fn macros() -> SectionSpec {
    SectionSpec::new("Macros")
        .params((1..=MACROS / 2).map(|index| format!("Macro {index}")))
        .params((MACROS / 2 + 1..=MACROS).map(|index| format!("Macro {index}")))
}

fn effect(name: &str, fields: &[&str]) -> SectionSpec {
    SectionSpec::new(name.to_owned())
        .prefix(format!("{name} "))
        .enable(format!("{name} On"))
        .params(fields.iter().map(|field| format!("{name} {field}")))
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let voice = SectionSpec::new("Voice")
        .row([
            param("Voice Mode"),
            param("Polyphony"),
            param("Glide"),
            param("Velocity Sensitivity"),
            slider("Level"),
        ])
        .params([
            "Legato",
            "Always Glide",
            "Glide Curve",
            "Master Tune (cents)",
        ])
        .params(["Mod Wheel", "Aftertouch"]);
    let mut oscillators: Vec<SectionSpec> = OSCILLATOR_NAMES.map(oscillator).into();
    oscillators.extend([
        SectionSpec::new("Sub")
            .prefix("Sub ")
            .enable("Sub On")
            .params(["Sub Shape", "Sub Octave", "Sub Level"])
            .params(["Sub Pan", "Sub Route"]),
        SectionSpec::new("Noise")
            .prefix("Noise ")
            .enable("Noise On")
            .params(["Noise Color", "Noise Level", "Noise Pan"])
            .params(["Noise Pitch", "Noise Key Track", "Noise Route"]),
        SectionSpec::new("Pitch envelope")
            .prefix("Pitch Env ")
            .params(["Pitch Env Amount", "Pitch Env Decay", "Pitch Env Curve"]),
        voice,
    ]);
    let mut filters: Vec<SectionSpec> = FILTER_NAMES.map(filter).into();
    filters.push(SectionSpec::new("Routing").params(["Filter Routing"]));
    LayoutSpec::new(LayoutWidth::Wide)
        .accent(EditorAccent::Aqua)
        .tab("Osc", oscillators)
        .tab("Filter", filters)
        .tab("Env", (0..ENVELOPES).map(envelope_section).collect())
        .tab("LFO", (0..LFOS).map(lfo).collect())
        .tab("Macro", vec![macros()])
        .tab("Mod", (0..MOD_SLOTS).map(mod_slot).collect())
        .tab(
            "FX",
            vec![
                effect("Hyper", &["Rate", "Detune", "Unison", "Mix"]),
                effect("Distortion", &["Mode", "Shape", "Drive", "Mix"]),
                effect("Flanger", &["Rate", "Depth", "Feedback", "Mix"]),
                effect("Phaser", &["Rate", "Depth", "Feedback", "Mix"]),
                effect("Chorus", &["Rate", "Depth", "Mix"]),
                effect("Delay", &["Sync", "Time", "Feedback", "Mix", "Ping-pong"]),
                effect(
                    "Compressor",
                    &["Threshold", "Ratio", "Attack", "Release", "Gain"],
                ),
                effect("Reverb", &["Size", "Decay", "Damping", "Mix"]),
                effect("EQ", &["Low Freq", "Low Gain", "High Freq", "High Gain"]),
                effect("FX Filter", &["Type", "Cutoff", "Resonance", "Mix"]),
            ],
        )
}
