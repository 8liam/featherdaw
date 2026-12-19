//! Xenology's editor: common settings, one tab per partial, the pair
//! structures, the macros and matrix, and the effects.

use super::config::{FILTER_BAND, FILTER_HIGH, FILTER_LOW, FILTER_PEAK};
use super::config::{FILTER_LADDER, FILTER_OFF, MOD_SLOTS, PITCH_ENV_RANGE};
use super::params::*;
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, curve, envelope, param,
    slider,
};
use crate::param::ParamId;

/// Points across the filter response, and its frequency and level span.
const RESPONSE_POINTS: usize = 64;
const RESPONSE_HZ: (f64, f64) = (20.0, 20_000.0);
const RESPONSE_DB: (f64, f64) = (-36.0, 18.0);
/// Rate the response is drawn at.
const DRAW_RATE: f64 = 48_000.0;
/// Resonance 0 to 1 draws as Q from the first to the second.
const DRAW_Q: (f64, f64) = (0.5, 12.0);
/// Points along each pitch envelope segment, and the hold before release.
const SEGMENT_POINTS: usize = 12;
const HOLD_WIDTH: f64 = 0.15;
/// Times are drawn on a square-root scale so short ones stay visible.
const TIME_EXPONENT: f64 = 0.5;

fn read(value: ValueOf<'_>, id: usize) -> f64 {
    value(ParamId(id as u32))
}

/// The filter response of partial `P` at its cutoff and resonance.
fn filter_curve<const P: usize>(value: ValueOf<'_>) -> CurvePoints {
    let kind = read(value, partial(P, P_FILTER_TYPE)).round() as usize;
    let cutoff = read(value, partial(P, P_CUTOFF));
    let resonance = read(value, partial(P, P_RESONANCE)).clamp(0.0, 1.0);
    let q = DRAW_Q.0 + (DRAW_Q.1 - DRAW_Q.0) * resonance * resonance;
    let coeffs = match kind {
        FILTER_LOW | FILTER_LADDER => Coeffs::low_pass(cutoff, q, DRAW_RATE),
        FILTER_HIGH => Coeffs::high_pass(cutoff, q, DRAW_RATE),
        FILTER_BAND => Coeffs::band_pass(cutoff, q, DRAW_RATE),
        FILTER_PEAK => Coeffs::peaking(cutoff, q, 6.0 + 6.0 * resonance, DRAW_RATE),
        _ => Coeffs::IDENTITY,
    };
    let (low, high) = RESPONSE_HZ;
    (0..=RESPONSE_POINTS)
        .map(|step| {
            let x = step as f64 / RESPONSE_POINTS as f64;
            let freq = low * (high / low).powf(x);
            let mut gain = coeffs.magnitude(freq, DRAW_RATE);
            if kind == FILTER_LADDER {
                gain *= gain;
            }
            if kind == FILTER_OFF {
                gain = 1.0;
            }
            let db = 20.0 * gain.max(1e-6).log10();
            let y = (db - RESPONSE_DB.0) / (RESPONSE_DB.1 - RESPONSE_DB.0);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// The pitch envelope of partial `P`: up to its depth over the attack, back
/// over the decay, held, then the release.
fn pitch_curve<const P: usize>(value: ValueOf<'_>) -> CurvePoints {
    let depth = read(value, partial(P, P_PITCH_DEPTH)) / PITCH_ENV_RANGE;
    let scale = |offset: usize| {
        read(value, partial(P, P_PITCH_ENV + offset))
            .max(0.0)
            .powf(TIME_EXPONENT)
    };
    let (attack, decay) = (scale(0), scale(1));
    let total = (attack + decay).max(1e-9);
    let spare = 1.0 - HOLD_WIDTH;
    let attack_end = attack / total * spare;
    let level = |amount: f64| (0.5 + 0.5 * depth * amount).clamp(0.0, 1.0) as f32;
    let mut points = vec![[0.0, level(0.0)]];
    for step in 1..=SEGMENT_POINTS {
        let t = step as f64 / SEGMENT_POINTS as f64;
        points.push([(attack_end * t) as f32, level(t)]);
    }
    for step in 1..=SEGMENT_POINTS {
        let t = step as f64 / SEGMENT_POINTS as f64;
        let x = attack_end + (spare - attack_end) * t;
        points.push([x as f32, level((1.0 - t).powi(2))]);
    }
    points.push([1.0, level(0.0)]);
    points
}

const FILTER_CURVES: [crate::layout::CurveFn; 4] = [
    filter_curve::<0>,
    filter_curve::<1>,
    filter_curve::<2>,
    filter_curve::<3>,
];
const PITCH_CURVES: [crate::layout::CurveFn; 4] = [
    pitch_curve::<0>,
    pitch_curve::<1>,
    pitch_curve::<2>,
    pitch_curve::<3>,
];

fn partial_tab(index: usize) -> Vec<SectionSpec> {
    let prefix = format!("P{} ", index + 1);
    let field = |name: &str| format!("{prefix}{name}");
    let lfo = |number: usize| {
        let lfo_prefix = format!("{prefix}LFO {number} ");
        let lfo_field = |name: &str| format!("{lfo_prefix}{name}");
        SectionSpec::new(format!("LFO {number}"))
            .prefix(lfo_prefix.clone())
            .params([
                lfo_field("Shape"),
                lfo_field("Rate"),
                lfo_field("Sync"),
                lfo_field("Fade"),
            ])
            .params([
                lfo_field("Pitch"),
                lfo_field("Filter"),
                lfo_field("Amp"),
                lfo_field("Pan"),
            ])
    };
    vec![
        SectionSpec::new("Oscillator")
            .prefix(prefix.clone())
            .enable(field("On"))
            .params([field("Wave"), field("Wave Mod")])
            .params([field("Coarse"), field("Fine (cents)"), field("Pan")])
            .row([slider(field("Level"))]),
        SectionSpec::new("Range")
            .prefix(prefix.clone())
            .params([field("Key Low"), field("Key High")])
            .params([field("Vel Low"), field("Vel High"), field("Vel Sens")]),
        SectionSpec::new("Pitch envelope")
            .prefix(format!("{prefix}Pitch "))
            .row([curve(PITCH_CURVES[index])])
            .params([
                field("Pitch Depth"),
                field("Pitch Attack"),
                field("Pitch Decay"),
                field("Pitch Release"),
            ]),
        SectionSpec::new("Filter")
            .prefix(prefix.clone())
            .row([curve(FILTER_CURVES[index])])
            .params([field("Filter Type")])
            .params([
                field("Cutoff"),
                field("Resonance"),
                field("Key Follow"),
                field("Filter Env"),
            ]),
        SectionSpec::new("Filter envelope")
            .prefix(format!("{prefix}Filter "))
            .row([envelope(&format!("{prefix}Filter "))])
            .row(adsr(&format!("{prefix}Filter "))),
        SectionSpec::new("Amp envelope")
            .prefix(format!("{prefix}Amp "))
            .row([envelope(&format!("{prefix}Amp "))])
            .row(adsr(&format!("{prefix}Amp "))),
        lfo(1),
        lfo(2),
    ]
}

fn structure(pair: &str) -> SectionSpec {
    SectionSpec::new(format!("Partials {pair}"))
        .prefix(format!("Structure {pair} "))
        .params([
            format!("Structure {pair}"),
            format!("Structure {pair} Amount"),
        ])
}

fn mod_slot(index: usize) -> SectionSpec {
    let prefix = format!("Mod {} ", index + 1);
    let field = |name: &str| format!("{prefix}{name}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .params([
            field("Source"),
            field("Target"),
            field("Destination"),
            field("Amount"),
        ])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut spec = LayoutSpec::new(LayoutWidth::Wide).tab(
        "Common",
        vec![
            SectionSpec::new("Voice").row([param("Voice Mode"), param("Portamento")]),
            SectionSpec::new("Unison").params(["Unison", "Unison Detune (cents)", "Analog Feel"]),
            SectionSpec::new("Output").row([slider("Level")]),
        ],
    );
    for index in 0..super::config::PARTIALS {
        spec = spec.tab(format!("Partial {}", index + 1), partial_tab(index));
    }
    spec.tab("Structure", vec![structure("1-2"), structure("3-4")])
        .tab(
            "Mod",
            std::iter::once(
                SectionSpec::new("Macros").params(["Macro 1", "Macro 2", "Macro 3", "Macro 4"]),
            )
            .chain((0..MOD_SLOTS).map(mod_slot))
            .collect(),
        )
        .tab(
            "Effects",
            vec![
                SectionSpec::new("Multi-effect")
                    .prefix("FX ")
                    .params(["FX Type"])
                    .params([
                        "FX Rate",
                        "FX Depth",
                        "FX Feedback",
                        "FX Tone",
                        "FX Time",
                        "FX Mix",
                    ]),
                SectionSpec::new("Chorus").prefix("Chorus ").params([
                    "Chorus Send",
                    "Chorus Rate",
                    "Chorus Depth",
                ]),
                SectionSpec::new("Reverb").prefix("Reverb ").params([
                    "Reverb Send",
                    "Reverb Size",
                    "Reverb Decay",
                ]),
            ],
        )
}
