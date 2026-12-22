//! Stack's editor: oscillators, filters, envelopes, modulation, voicing
//! with the arpeggiator, and effects, one tab each.

use super::super::display;
use super::fx::eq_picture;
use super::params::{
    FILTER, FILTER_CUTOFF, FILTER_LEN, FILTER_RESONANCE, FILTER_TYPE, LFO, LFO_LEN, LFO_PHASE,
    LFO_WAVE, OSC, OSC_LEN, OSC_WAVE, REVERB,
};
use crate::ParamId;
use crate::layout::{
    CurvePoints, FilterShape, ItemSpec, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, WaveShape,
    adsr, choice_of, curve, cycle, envelope, filter_curve, param, response, slider, timeline, wave,
    wave_curve,
};

const OSCILLATORS: usize = 4;
const FILTERS: usize = 2;
const ENVELOPES: usize = 4;
const LFOS: usize = 2;
const MOD_SLOTS: usize = 8;
/// Oscillator pairs that cross-modulate.
const PAIRS: [&str; 2] = ["Osc 1>2", "Osc 3>4"];

/// Osc Wave labels, in value order; the hyper saw draws as one saw.
const OSC_SHAPES: [WaveShape; 6] = [
    WaveShape::Sine,
    WaveShape::Triangle,
    WaveShape::Saw,
    WaveShape::Square,
    WaveShape::Noise,
    WaveShape::Saw,
];
/// Filter Type labels, in value order; both low passes draw as one, and the
/// formant filter as a band pass.
const FILTER_SHAPES: [FilterShape; 6] = [
    FilterShape::Off,
    FilterShape::LowPass,
    FilterShape::LowPass,
    FilterShape::HighPass,
    FilterShape::BandPass,
    FilterShape::BandPass,
];
/// LFO Wave labels, in value order, as signed directions of a basic shape:
/// Saw Down is a saw played backwards.
const LFO_SHAPES: [(WaveShape, f64); 6] = [
    (WaveShape::Sine, 1.0),
    (WaveShape::Triangle, 1.0),
    (WaveShape::Saw, 1.0),
    (WaveShape::Saw, -1.0),
    (WaveShape::Square, 1.0),
    (WaveShape::Noise, 1.0),
];

fn id(index: usize) -> ParamId {
    ParamId(index as u32)
}

fn osc_shape<const INDEX: usize>(value: ValueOf<'_>) -> CurvePoints {
    let choice = value(id(OSC + INDEX * OSC_LEN + OSC_WAVE));
    wave_curve(choice_of(&OSC_SHAPES, choice, WaveShape::Saw))
}

fn filter_response<const INDEX: usize>(value: ValueOf<'_>) -> CurvePoints {
    let base = FILTER + INDEX * FILTER_LEN;
    let shape = choice_of(
        &FILTER_SHAPES,
        value(id(base + FILTER_TYPE)),
        FilterShape::Off,
    );
    filter_curve(
        shape,
        value(id(base + FILTER_CUTOFF)),
        value(id(base + FILTER_RESONANCE)),
    )
}

fn lfo_shape<const INDEX: usize>(value: ValueOf<'_>) -> CurvePoints {
    let base = LFO + INDEX * LFO_LEN;
    let (shape, sign) = choice_of(
        &LFO_SHAPES,
        value(id(base + LFO_WAVE)),
        (WaveShape::Sine, 1.0),
    );
    let phase = value(id(base + LFO_PHASE));
    cycle(|x| sign * shape.at(x + phase))
}

fn osc_picture(index: usize) -> ItemSpec {
    match index {
        0 => wave(osc_shape::<0>),
        1 => wave(osc_shape::<1>),
        2 => wave(osc_shape::<2>),
        _ => wave(osc_shape::<3>),
    }
}

fn filter_picture(index: usize) -> ItemSpec {
    match index {
        0 => curve(filter_response::<0>),
        _ => curve(filter_response::<1>),
    }
}

fn lfo_picture(index: usize) -> ItemSpec {
    match index {
        0 => wave(lfo_shape::<0>),
        _ => wave(lfo_shape::<1>),
    }
}

fn numbered(name: &str, index: usize) -> String {
    format!("{name} {} ", index + 1)
}

fn oscillator(index: usize) -> SectionSpec {
    let prefix = numbered("Osc", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .enable(field("On"))
        .row([osc_picture(index), param(field("Wave"))])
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
        .row([filter_picture(index)])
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
        .row([lfo_picture(index), param(field("Wave"))])
        .params([field("Rate"), field("Sync"), field("Phase")])
}

fn mod_slot(index: usize) -> SectionSpec {
    let prefix = numbered("Mod", index);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([field("Source"), field("Destination"), field("Amount")])
}

/// The reverb's tail at its mix.
fn tail_picture(value: ValueOf<'_>) -> CurvePoints {
    let read = |index: usize| display::read(value, index as u32);
    display::tail(read(REVERB + 2), read(REVERB + 4))
}

fn effect(name: &str, picture: Option<ItemSpec>, fields: &[&str]) -> SectionSpec {
    let section = SectionSpec::new(name.to_owned())
        .prefix(format!("{name} "))
        .enable(format!("{name} On"));
    picture
        .into_iter()
        .fold(section, |section, picture| section.row([picture]))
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
    filters.push(SectionSpec::new("Routing").row([param("Filter Routing").label("Order")]));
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
                effect("Chorus", None, &["Rate", "Depth", "Mix"]),
                effect("Phaser", None, &["Rate", "Depth", "Feedback", "Mix"]),
                effect(
                    "Delay",
                    None,
                    &["Sync", "Time", "Feedback", "Ping-Pong", "Mix"],
                ),
                effect(
                    "EQ",
                    Some(response(eq_picture)),
                    &["Low", "Mid", "Mid Freq", "High"],
                ),
                effect(
                    "Reverb",
                    Some(timeline(tail_picture)),
                    &["Size", "Decay", "Damping", "Mix"],
                ),
            ],
        )
}
