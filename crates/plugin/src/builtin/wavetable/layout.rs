//! Wavetable's editor: the oscillators with their tables drawn as stacks of
//! frames, the filter responses and envelopes, then the LFO shapes and the
//! matrix as a grid of source, destination and amount rows.

use std::f64::consts::TAU;

use super::config::*;
use super::params::*;
use super::preview;
use crate::builtin::dsp::Coeffs;
use crate::layout::{
    CurvePoints, FramesFn, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, curve, envelope,
    frames, param,
};
use crate::param::ParamId;

/// Points across each drawn curve.
const CURVE_POINTS: usize = 128;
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

/// The response of the filter whose block starts at `BASE`: its cutoff,
/// resonance, mode and slope.
fn filter_curve<const BASE: usize>(value: ValueOf<'_>) -> CurvePoints {
    let field = |id: usize| read(value, BASE + id - FILTER_MODE);
    let mode = field(FILTER_MODE).round() as usize;
    let steep = field(FILTER_SLOPE).round() as usize == SLOPE_24;
    let cutoff = field(FILTER_CUTOFF);
    let resonance = field(FILTER_RESONANCE).clamp(0.0, 1.0);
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

const FRAMES: [FramesFn; OSCILLATORS] = [preview::frames::<0>, preview::frames::<1>];
const LFO_CURVES: [fn(ValueOf<'_>) -> CurvePoints; LFOS] = [lfo_curve::<0>, lfo_curve::<1>];

fn oscillator(index: usize) -> SectionSpec {
    let prefix = format!("Osc {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .enable(field("On"))
        .row([frames(FRAMES[index], index)])
        .params([
            field("Table"),
            field("Imported"),
            field("Position"),
            field("Level"),
        ])
        .params([field("Warp Mode"), field("Warp"), field("Random Phase")])
        .params([
            field("Octave"),
            field("Semi"),
            field("Fine (cents)"),
            field("Pan"),
        ])
        .params([
            field("Unison"),
            field("Detune (cents)"),
            field("Blend"),
            field("Spread"),
        ])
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
    // Labels of one line, so all the slots fit a laptop's window.
    (1..=MOD_SLOTS).fold(SectionSpec::new("Matrix"), |section, slot| {
        section.row(
            ["Source", "Destination", "Amount"]
                .map(|field| param(format!("Mod {slot} {field}")).label(format!("{slot} {field}"))),
        )
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let sources = SectionSpec::new("Sub and noise")
        .params(["Sub Shape", "Sub Octave", "Sub Level"])
        .params(["Noise Color", "Noise Level"]);
    let voice = SectionSpec::new("Voice")
        .params(["Voice Mode", "Polyphony", "Glide"])
        .params(["Velocity", "Level"]);
    let filter = |title: &str, draw| {
        let field = |field: &str| format!("{title} {field}");
        SectionSpec::new(title.to_owned())
            .prefix(format!("{title} "))
            .row([curve(draw)])
            .params([field("Mode"), field("Slope")])
            .params([field("Cutoff"), field("Resonance"), field("Drive")])
            .params([field("Key Track"), field("Env Amount")])
    };
    let first = filter("Filter", filter_curve::<FILTER_MODE>);
    let second = filter("Filter 2", filter_curve::<FILTER_2>)
        .enable("Filter 2 On")
        .params(["Filter Routing"]);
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
                first,
                second,
                envelope_section("Env 1 (amp)", "Amp "),
                envelope_section("Env 2", "Env 2 "),
                envelope_section("Env 3", "Env 3 "),
            ],
        )
        .tab("Mod", vec![lfo(0), lfo(1), matrix()])
}
