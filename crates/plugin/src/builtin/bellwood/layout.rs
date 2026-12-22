//! Bellwood's editor: the struck modes as stems on an octave axis, and the
//! ring of the summed modes over time. Both come from the functions the
//! voice uses, so they move with Model, Hardness, Position, Stretch, Decay
//! and Damping.

use super::config::*;
use super::params::*;
use super::voice::{
    contact_response, contact_seconds, mode_decay_ms, model_index, position_weight, stretched,
};
use crate::ParamId;
use crate::builtin::instrument::hz;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, param, slider, tap_points, taps,
    timeline,
};

fn read(value: ValueOf<'_>, index: usize) -> f64 {
    value(ParamId(index as u32))
}

/// Each mode's level at middle C, struck at full velocity, against the
/// loudest.
fn mode_levels(value: ValueOf<'_>) -> [(f64, f64); MODES] {
    let model = &MODELS[model_index(read(value, MODEL))];
    let stretch = read(value, STRETCH);
    let contact = contact_seconds(read(value, HARDNESS));
    let fundamental = hz(MIDDLE_C);
    let levels: [(f64, f64); MODES] = std::array::from_fn(|index| {
        let ratio = stretched(model, index, stretch);
        let level = model.gains[index]
            * position_weight(index, read(value, POSITION))
            * contact_response(fundamental * ratio, contact);
        (ratio, level)
    });
    let loudest = levels
        .iter()
        .map(|&(_, level)| level)
        .fold(f64::MIN_POSITIVE, f64::max);
    levels.map(|(ratio, level)| (ratio, level / loudest))
}

/// The struck modes as stems: across is octaves above the lowest mode,
/// up is level.
pub(super) fn modes_picture(value: ValueOf<'_>) -> CurvePoints {
    let levels = mode_levels(value);
    let lowest = levels
        .iter()
        .map(|&(ratio, _)| ratio)
        .fold(f64::MAX, f64::min);
    tap_points(
        levels
            .iter()
            .map(|&(ratio, level)| ((ratio / lowest).log2() / CURVE_OCTAVES, level)),
    )
}

/// The summed modes' envelope at middle C over `CURVE_SPAN_MS`.
pub(super) fn ring_picture(value: ValueOf<'_>) -> CurvePoints {
    let model = &MODELS[model_index(read(value, MODEL))];
    let levels = mode_levels(value);
    let decays: [f64; MODES] = std::array::from_fn(|index| {
        mode_decay_ms(
            model,
            index,
            read(value, DECAY),
            read(value, DAMPING),
            MIDDLE_C,
            read(value, STRETCH),
        )
    });
    let total: f64 = levels
        .iter()
        .map(|&(_, level)| level)
        .sum::<f64>()
        .max(f64::MIN_POSITIVE);
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let ms = x * CURVE_SPAN_MS;
            let sum: f64 = levels
                .iter()
                .zip(&decays)
                .map(|(&(_, level), &decay)| level * 0.001_f64.powf(ms / decay.max(1.0)))
                .sum();
            [x as f32, (sum / total).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Body")
                .row([taps(modes_picture)])
                .params(["Model", "Stretch"]),
            SectionSpec::new("Mallet").params([
                "Hardness",
                "Mallet Noise",
                "Position",
                "Velocity Hardness",
            ]),
            SectionSpec::new("Ring")
                .row([timeline(ring_picture)])
                .params(["Decay", "Damping", "Release", "Sustain"]),
            SectionSpec::new("Resonator").params(["Resonator", "Motor", "Motor Rate"]),
            SectionSpec::new("Output").row([
                param("Velocity"),
                param("Spread"),
                param("Tone"),
                param("Tune"),
                param("Fine"),
                slider("Level"),
            ]),
        ],
    )
}
