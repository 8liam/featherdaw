//! Atlas's editor: voicing and effects, then one tab per layer.

use super::super::instrument::param_id;
use super::config::{
    ATLAS_LAYERS, DELAY_FEEDBACK, DELAY_MIX, DELAY_TIME, REVERB_DECAY, REVERB_MIX,
};
use super::params::SPECS;
use crate::ParamId;
use crate::builtin::display;
use crate::layout::{
    BASIC_FILTERS, CurvePoints, FilterShape, ItemSpec, KeyMap, LayoutSpec, LayoutWidth,
    SectionSpec, ValueOf, adsr, choice_of, curve, envelope, filter_curve, keys, param, slider,
    taps, timeline,
};

/// Key Low, Key High, Filter, Cutoff and Resonance of each layer.
const KEY_LOW: [ParamId; ATLAS_LAYERS] = [
    param_id(&SPECS, "Layer 1 Key Low"),
    param_id(&SPECS, "Layer 2 Key Low"),
    param_id(&SPECS, "Layer 3 Key Low"),
    param_id(&SPECS, "Layer 4 Key Low"),
];
const KEY_HIGH: [ParamId; ATLAS_LAYERS] = [
    param_id(&SPECS, "Layer 1 Key High"),
    param_id(&SPECS, "Layer 2 Key High"),
    param_id(&SPECS, "Layer 3 Key High"),
    param_id(&SPECS, "Layer 4 Key High"),
];
const FILTER: [ParamId; ATLAS_LAYERS] = [
    param_id(&SPECS, "Layer 1 Filter"),
    param_id(&SPECS, "Layer 2 Filter"),
    param_id(&SPECS, "Layer 3 Filter"),
    param_id(&SPECS, "Layer 4 Filter"),
];
const CUTOFF: [ParamId; ATLAS_LAYERS] = [
    param_id(&SPECS, "Layer 1 Cutoff"),
    param_id(&SPECS, "Layer 2 Cutoff"),
    param_id(&SPECS, "Layer 3 Cutoff"),
    param_id(&SPECS, "Layer 4 Cutoff"),
];
const RESONANCE: [ParamId; ATLAS_LAYERS] = [
    param_id(&SPECS, "Layer 1 Resonance"),
    param_id(&SPECS, "Layer 2 Resonance"),
    param_id(&SPECS, "Layer 3 Resonance"),
    param_id(&SPECS, "Layer 4 Resonance"),
];
/// The keyboard every layer's zone is drawn on: the full 88 keys.
const SHOWN_KEYS: [u8; 2] = [21, 108];

fn zone<const LAYER: usize>(value: ValueOf<'_>) -> KeyMap {
    let key = |id: ParamId| value(id).round().clamp(0.0, 127.0) as u8;
    KeyMap {
        low: SHOWN_KEYS[0],
        high: SHOWN_KEYS[1],
        zones: vec![[key(KEY_LOW[LAYER]), key(KEY_HIGH[LAYER])]],
        marks: Vec::new(),
    }
}

/// The delay's echoes over [`display::config::ECHO_SPAN_MS`].
fn echo_picture(value: ValueOf<'_>) -> CurvePoints {
    let read = |index: usize| display::read(value, index as u32);
    display::echoes(read(DELAY_TIME), read(DELAY_FEEDBACK), read(DELAY_MIX))
}

/// The reverb's tail at its mix.
fn tail_picture(value: ValueOf<'_>) -> CurvePoints {
    let read = |index: usize| display::read(value, index as u32);
    display::tail(read(REVERB_DECAY), read(REVERB_MIX))
}

fn response<const LAYER: usize>(value: ValueOf<'_>) -> CurvePoints {
    let shape = choice_of(&BASIC_FILTERS, value(FILTER[LAYER]), FilterShape::Off);
    filter_curve(shape, value(CUTOFF[LAYER]), value(RESONANCE[LAYER]))
}

/// The key zone and filter pictures of layer `index`.
fn pictures(index: usize) -> (ItemSpec, ItemSpec) {
    match index {
        0 => (keys(zone::<0>), curve(response::<0>)),
        1 => (keys(zone::<1>), curve(response::<1>)),
        2 => (keys(zone::<2>), curve(response::<2>)),
        _ => (keys(zone::<3>), curve(response::<3>)),
    }
}

fn layer(index: usize) -> Vec<SectionSpec> {
    let prefix = format!("Layer {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    let (zone_picture, filter_picture) = pictures(index);
    vec![
        SectionSpec::new("Mix").prefix(prefix.clone()).row([
            param(field("Transpose")),
            param(field("Tune")).unit(" ct"),
            param(field("Pan")),
            slider(field("Volume")),
        ]),
        SectionSpec::new("Keys")
            .prefix(prefix.clone())
            .row([zone_picture])
            .params([field("Key Low"), field("Key High")]),
        SectionSpec::new("Envelope")
            .prefix(prefix.clone())
            .row([param(field("Envelope")).label("Source")])
            .row([envelope(&prefix)])
            .row(adsr(&prefix)),
        SectionSpec::new("Filter")
            .prefix(prefix.clone())
            .row([filter_picture])
            .row([param(field("Filter")).label("Type")])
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
            "Chorus Rate",
            "Chorus Depth",
            "Chorus Mix",
        ]),
        SectionSpec::new("Delay")
            .prefix("Delay ")
            .row([taps(echo_picture)])
            .params(["Delay Time", "Delay Feedback", "Delay Mix"]),
        SectionSpec::new("Reverb")
            .prefix("Reverb ")
            .row([timeline(tail_picture)])
            .params(["Reverb Size", "Reverb Decay", "Reverb Mix"]),
    ];
    (0..ATLAS_LAYERS).fold(
        LayoutSpec::new(LayoutWidth::Medium).tab("Main", main),
        |spec, index| spec.tab(format!("Layer {}", index + 1), layer(index)),
    )
}
