//! Wavetable's editor: the oscillators with their current frame drawn, the
//! filter response and both envelopes, then the LFO shapes and the matrix
//! as a grid of source, destination and amount rows.

use std::f64::consts::TAU;

use super::config::*;
use super::params::*;
use super::tables::{frame_position, tables};
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, curve, envelope, param,
    slider,
};
use crate::param::ParamId;

/// Points across each drawn curve.
const CURVE_POINTS: usize = 128;
/// The band-limited copy drawn: smooth, yet every edge still shows.
const DRAW_LEVEL: usize = 2;
/// The filter response span, and the rate it is drawn at.
const RESPONSE_HZ: (f64, f64) = (20.0, 20_000.0);
const RESPONSE_DB: (f64, f64) = (-36.0, 18.0);
const DRAW_RATE: f64 = 48_000.0;
/// Resonance 0 to 1 draws as Q from the first to the second.
const DRAW_Q: (f64, f64) = (0.5, 12.0);

fn read(value: ValueOf<'_>, id: usize) -> f64 {
    value(ParamId(id as u32))
}

/// Maps a -1 to 1 level into the 0 to 1 curve box.
fn level_y(level: f64) -> f32 {
    (0.5 + 0.5 * level).clamp(0.0, 1.0) as f32
}

/// The frame oscillator `O` plays now, at its position.
fn frame_curve<const O: usize>(value: ValueOf<'_>) -> CurvePoints {
    let table = (read(value, osc(O, OSC_TABLE)).round() as usize).min(TABLE_COUNT - 1);
    let (first, mix) = frame_position(read(value, osc(O, OSC_POSITION)));
    let table = &tables()[table];
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let sample = table.read(first, mix, DRAW_LEVEL, x.fract());
            [x as f32, level_y(f64::from(sample))]
        })
        .collect()
}

/// One cycle of LFO `L`'s shape. The random shape draws as held steps.
fn lfo_curve<const L: usize>(value: ValueOf<'_>) -> CurvePoints {
    let shape = read(value, LFO + L * LFO_STRIDE + LFO_SHAPE).round() as usize;
    const STEPS: [f64; 8] = [0.3, -0.7, 0.9, -0.2, 0.5, -0.9, 0.1, 0.7];
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let level = match shape {
                LFO_SINE => (x * TAU).sin(),
                LFO_TRIANGLE => 1.0 - 4.0 * (x - 0.5).abs(),
                LFO_SAW => 2.0 * x - 1.0,
                LFO_SQUARE => {
                    if x < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                _ => STEPS[((x * STEPS.len() as f64) as usize).min(STEPS.len() - 1)],
            };
            [x as f32, level_y(level * 0.9)]
        })
        .collect()
}

/// The filter's response at its cutoff, resonance, mode and slope.
fn filter_curve(value: ValueOf<'_>) -> CurvePoints {
    let mode = read(value, FILTER_MODE).round() as usize;
    let steep = read(value, FILTER_SLOPE).round() as usize == SLOPE_24;
    let cutoff = read(value, FILTER_CUTOFF);
    let resonance = read(value, FILTER_RESONANCE).clamp(0.0, 1.0);
    let q = DRAW_Q.0 + (DRAW_Q.1 - DRAW_Q.0) * resonance * resonance;
    let coeffs = match mode {
        MODE_HIGH => Coeffs::high_pass(cutoff, q, DRAW_RATE),
        MODE_BAND => Coeffs::band_pass(cutoff, q, DRAW_RATE),
        MODE_LOW => Coeffs::low_pass(cutoff, q, DRAW_RATE),
        _ => Coeffs::IDENTITY,
    };
    let (low, high) = RESPONSE_HZ;
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            let freq = low * (high / low).powf(x);
            let mut gain = coeffs.magnitude(freq, DRAW_RATE);
            if steep {
                gain *= gain;
            }
            let db = 20.0 * gain.max(1e-6).log10();
            let y = (db - RESPONSE_DB.0) / (RESPONSE_DB.1 - RESPONSE_DB.0);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

const FRAME_CURVES: [fn(ValueOf<'_>) -> CurvePoints; OSCILLATORS] =
    [frame_curve::<0>, frame_curve::<1>];
const LFO_CURVES: [fn(ValueOf<'_>) -> CurvePoints; LFOS] = [lfo_curve::<0>, lfo_curve::<1>];

fn oscillator(index: usize) -> SectionSpec {
    let prefix = format!("Osc {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .enable(field("On"))
        .row([curve(FRAME_CURVES[index])])
        .params([field("Table"), field("Position")])
        .params([field("Octave"), field("Semi"), field("Fine (cents)")])
        .params([
            field("Unison"),
            field("Detune (cents)"),
            field("Spread"),
            field("Random Phase"),
        ])
        .row([param(field("Pan")), slider(field("Level"))])
}

fn lfo(index: usize) -> SectionSpec {
    let prefix = format!("LFO {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .row([curve(LFO_CURVES[index])])
        .params([field("Shape"), field("Sync")])
        .params([field("Rate"), field("Retrigger")])
}

fn matrix() -> SectionSpec {
    (1..=MOD_SLOTS).fold(SectionSpec::new("Matrix"), |section, slot| {
        section.params([
            format!("Mod {slot} Source"),
            format!("Mod {slot} Destination"),
            format!("Mod {slot} Amount"),
        ])
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let sources = SectionSpec::new("Sub and noise")
        .params(["Sub Shape", "Sub Octave", "Sub Level"])
        .params(["Noise Color", "Noise Level"]);
    let voice = SectionSpec::new("Voice")
        .params(["Voice Mode", "Polyphony", "Glide"])
        .row([param("Velocity"), slider("Level")]);
    let filter = SectionSpec::new("Filter")
        .prefix("Filter ")
        .row([curve(filter_curve)])
        .params(["Filter Mode", "Filter Slope"])
        .params(["Filter Cutoff", "Filter Resonance", "Filter Drive"])
        .params(["Filter Key Track", "Filter Env Amount"]);
    let envelope_section = |title: &str, prefix: &str| {
        SectionSpec::new(title.to_owned())
            .prefix(prefix.to_owned())
            .row([envelope(prefix)])
            .row(adsr(prefix))
    };
    LayoutSpec::new(LayoutWidth::Wide)
        .tab("Osc", vec![oscillator(0), oscillator(1), sources, voice])
        .tab(
            "Filter",
            vec![
                filter,
                envelope_section("Env 1 (amp)", "Amp "),
                envelope_section("Env 2", "Env 2 "),
            ],
        )
        .tab("Mod", vec![lfo(0), lfo(1), matrix()])
}
