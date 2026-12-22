//! Filament's editor: the source as a ridge of spectra with the moment
//! playing lit, the drawn partial filter with a point to drag for each of
//! its steps, and what the ripple and cutoff leave of the harmonics.

use std::f64::consts::TAU;
use std::sync::Arc;

use super::config::*;
use super::map::PartialMap;
use super::params::*;
use super::patch::{shape_db, shape_points};
use super::sources::GENERATED_MAPS;
use crate::layout::{
    CurvePoints, FrameStack, LayoutSpec, LayoutWidth, SectionSpec, ValueOf, adsr, curve, envelope,
    frames, param, point_curve, slider,
};
use crate::param::ParamId;

/// Points across each drawn curve.
const CURVE_POINTS: usize = 192;
/// Spectra in the ridge, and points across each.
const RIDGE_FRAMES: usize = 24;
const RIDGE_POINTS: usize = 128;
/// Octaves the ridge spans, from one below the first harmonic.
const RIDGE_OCTAVES: f32 = 9.0;
/// Quietest level drawn on the ridge, in octaves of amplitude (-54 dB).
const RIDGE_FLOOR: f32 = 9.0;
/// Key the picture of the harmonics is drawn at: middle C, as log2 hertz.
const DRAW_HZ: f64 = UNPITCHED_ROOT;

/// Spectra of evenly spaced moments, first one first, each -1 to 1.
pub(super) type Ridge = Arc<[Vec<f32>]>;

fn read(value: ValueOf<'_>, id: usize) -> f64 {
    value(ParamId(id as u32))
}

/// `map` as spectra over the octaves above half its root, each partial a
/// spike as tall as its level in dB.
pub(super) fn ridge(map: &PartialMap) -> Vec<Vec<f32>> {
    let count = map.frames.clamp(2, RIDGE_FRAMES);
    let (mut pitch, mut amp) = (vec![0.0; map.slots], vec![0.0; map.slots]);
    let rows: Vec<Vec<f32>> = (0..count)
        .map(|frame| {
            let _ = map.read(frame as f32 / (count - 1) as f32, &mut pitch, &mut amp);
            let mut row = vec![0.0_f32; RIDGE_POINTS];
            for (pitch, amp) in pitch.iter().zip(&amp) {
                let at = (pitch + 1.0) / RIDGE_OCTAVES * (RIDGE_POINTS - 1) as f32;
                if at >= 0.0
                    && let Some(point) = row.get_mut(at.round() as usize)
                {
                    *point = point.max(*amp);
                }
            }
            row
        })
        .collect();
    let loudest = rows
        .iter()
        .flatten()
        .fold(f32::MIN_POSITIVE, |a, b| a.max(*b));
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|level| {
                    let octaves = (level / loudest).max(f32::MIN_POSITIVE).log2();
                    (1.0 + octaves / RIDGE_FLOOR).clamp(0.0, 1.0)
                })
                .collect()
        })
        .collect()
}

fn source(value: ValueOf<'_>, imported: Option<&[Vec<f32>]>) -> FrameStack {
    let source = read(value, SOURCE).round().max(0.0) as usize;
    let frames = match (GENERATED_MAPS.get(source), imported) {
        (Some(map), _) => ridge(map),
        (None, Some(imported)) => imported.to_vec(),
        (None, None) => ridge(&GENERATED_MAPS[0]),
    };
    let position = read(value, SCAN_POSITION).clamp(0.0, 1.0) as f32;
    let place = position * frames.len().saturating_sub(1) as f32;
    let first = place as usize;
    let mix = place.fract();
    let next = (first + 1).min(frames.len().saturating_sub(1));
    let current = frames[first]
        .iter()
        .zip(&frames[next])
        .map(|(a, b)| a + (b - a) * mix)
        .collect();
    FrameStack {
        frames,
        current,
        position,
    }
}

fn across(draw: impl Fn(f64) -> f64) -> CurvePoints {
    (0..=CURVE_POINTS)
        .map(|step| {
            let x = step as f64 / CURVE_POINTS as f64;
            [x as f32, draw(x).clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// The drawn filter in dB over log harmonics, through its own points.
fn shape(value: ValueOf<'_>) -> CurvePoints {
    let points = shape_points(|id| read(value, id));
    let (low, high) = SHAPE_DB;
    let mut drawn = across(|place| (shape_db(&points, place) - low) / (high - low));
    // The corners themselves, which the even steps may miss.
    drawn.extend(points.iter().map(|[place, gain]| {
        let level = (gain - low) / (high - low);
        [*place as f32, level.clamp(0.0, 1.0) as f32]
    }));
    drawn.sort_by(|a, b| a[0].total_cmp(&b[0]));
    drawn
}

/// What the ripple and cutoff leave of each harmonic at middle C.
fn left_over(value: ValueOf<'_>) -> CurvePoints {
    let cutoff = read(value, CUTOFF);
    let poles = read(value, FILTER_SLOPE) / DB_PER_OCTAVE;
    let resonance = read(value, RESONANCE);
    let (depth, density) = (read(value, RIPPLE_DEPTH), read(value, RIPPLE_DENSITY));
    let comb = read(value, RIPPLE_MODE).round() as usize == RIPPLE_COMB;
    let offset = read(value, RIPPLE_OFFSET);
    across(|x| {
        let octaves = x * f64::from(SHAPE_OCTAVES);
        let above = (DRAW_HZ * octaves.exp2() / cutoff.max(1.0)).log2();
        let low = 1.0 / (1.0 + (2.0 * poles * above).exp2()).sqrt();
        let near = above / f64::from(RESONANCE_WIDTH);
        let peak = 1.0 + resonance * f64::from(RESONANCE_GAIN) * (-near * near).exp2();
        let place = if comb {
            octaves.exp2() / f64::from(COMB_HARMONICS)
        } else {
            octaves
        };
        let wave = (TAU * (place * density + offset)).cos();
        // Halved so a resonant peak has room above the flat level.
        0.5 * low * peak * (1.0 - depth * (0.5 - 0.5 * wave))
    })
}

/// One cycle of LFO `L`. The random shape draws as held steps.
fn lfo_curve<const L: usize>(value: ValueOf<'_>) -> CurvePoints {
    const STEPS: [f64; 8] = [0.3, -0.7, 0.9, -0.2, 0.5, -0.9, 0.1, 0.7];
    let shape = read(value, LFO + L * LFO_STRIDE + LFO_SHAPE).round() as usize;
    across(|x| {
        let level = match shape {
            LFO_SINE => (x * TAU).sin(),
            LFO_TRIANGLE => 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs(),
            LFO_SAW => 2.0 * x - 1.0,
            LFO_SQUARE => 1.0 - 2.0 * (x * 2.0).floor().min(1.0),
            _ => STEPS[((x * STEPS.len() as f64) as usize).min(STEPS.len() - 1)],
        };
        0.5 + 0.45 * level
    })
}

const LFO_CURVES: [fn(ValueOf<'_>) -> CurvePoints; LFOS] = [lfo_curve::<0>, lfo_curve::<1>];

fn lfo(index: usize) -> SectionSpec {
    let prefix = format!("LFO {} ", index + 1);
    let field = |field: &str| format!("{prefix}{field}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .row([curve(LFO_CURVES[index])])
        .params([field("Shape"), field("Sync")])
        .params([field("Rate"), field("Retrigger")])
}

fn env(title: &str, prefix: &str) -> SectionSpec {
    SectionSpec::new(title.to_owned())
        .prefix(prefix.to_owned())
        .row([envelope(prefix)])
        .row(adsr(prefix))
}

fn partial_filter() -> SectionSpec {
    let handles = [
        ["Shape 1 Place", "Shape 1 Gain"],
        ["Shape 2 Place", "Shape 2 Gain"],
        ["Shape 3 Place", "Shape 3 Gain"],
        ["Shape 4 Place", "Shape 4 Gain"],
        ["Shape 5 Place", "Shape 5 Gain"],
        ["Shape 6 Place", "Shape 6 Gain"],
    ];
    let [a, b, c, d, e, f] = handles;
    SectionSpec::new("Partial filter")
        .prefix("Shape ")
        .row([point_curve(shape, handles)])
        .params(["Shape Amount"])
        .params([a, b, c].concat())
        .params([d, e, f].concat())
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
    LayoutSpec::new(LayoutWidth::Wide)
        .tab(
            "Source",
            vec![
                SectionSpec::new("Source")
                    .row([frames(source, 0)])
                    .params(["Source", "Scan Mode", "Freeze"])
                    .params(["Scan Position", "Scan Speed", "Blur"]),
                SectionSpec::new("Pitch")
                    .params(["Transpose", "Fine (cents)", "Pitch Follow", "Glide"])
                    .params(["Auto Root", "Root Key (MIDI)"]),
                SectionSpec::new("Voice")
                    .params(["Formant Keep", "Formant Shift", "Noise Balance"])
                    .params(["Partials", "Harmonic Stretch", "Phase Random"]),
                SectionSpec::new("Unison").params(["Unison", "Detune (cents)", "Spread"]),
                SectionSpec::new("Output")
                    .params(["Polyphony", "Velocity", "Pan"])
                    .row([slider("Level")]),
            ],
        )
        .tab(
            "Spectrum",
            vec![
                partial_filter(),
                SectionSpec::new("Ripple and cutoff")
                    .row([curve(left_over)])
                    .params(["Ripple Mode", "Ripple Depth", "Ripple Density"])
                    .params(["Ripple Rate", "Ripple Offset"])
                    .params(["Cutoff", "Resonance", "Filter Slope"])
                    .row([param("Key Track"), param("Filter Env")]),
            ],
        )
        .tab(
            "Motion",
            vec![
                env("Amp", "Amp "),
                env("Env 2", "Env 2 "),
                lfo(0),
                lfo(1),
                matrix(),
            ],
        )
}
