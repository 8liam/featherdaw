//! The ADSR picture and helpers that sample curves for the graph styles.

use super::config::{
    GRAPH_POINTS, RESPONSE_MAX_HZ, RESPONSE_MIN_HZ, SEGMENT_BEND, SEGMENT_POINTS, SUSTAIN_WIDTH,
    TIME_EXPONENT, TRANSFER_FLOOR_DB,
};
use super::types::CurvePoints;

/// An ADSR shape from times in any one unit and a sustain level 0 to 1. Long
/// times are compressed so a short attack stays visible next to a long
/// release; decay and release bend like the exponential envelopes they show.
pub fn envelope_curve(attack: f64, decay: f64, sustain: f64, release: f64) -> CurvePoints {
    let scale = |time: f64| time.max(0.0).powf(TIME_EXPONENT);
    let (attack, decay, release) = (scale(attack), scale(decay), scale(release));
    let total = attack + decay + release;
    let sustain = sustain.clamp(0.0, 1.0);
    let spare = 1.0 - SUSTAIN_WIDTH;
    let width = |time: f64| {
        if total > 0.0 {
            time / total * spare
        } else {
            spare / 3.0
        }
    };
    let attack_end = width(attack);
    let decay_end = attack_end + width(decay);
    let release_start = decay_end + SUSTAIN_WIDTH;
    let mut points = vec![[0.0, 0.0], [attack_end as f32, 1.0]];
    bend(&mut points, attack_end, decay_end, 1.0, sustain);
    points.push([release_start as f32, sustain as f32]);
    bend(&mut points, release_start, 1.0, sustain, 0.0);
    points
}

/// Appends an exponential-looking fall from `(x0, from)` to `(x1, to)`.
fn bend(points: &mut CurvePoints, x0: f64, x1: f64, from: f64, to: f64) {
    let floor = (-SEGMENT_BEND).exp();
    for step in 1..=SEGMENT_POINTS {
        let t = step as f64 / SEGMENT_POINTS as f64;
        let fall = (1.0 - (-SEGMENT_BEND * t).exp()) / (1.0 - floor);
        let x = x0 + (x1 - x0) * t;
        points.push([x as f32, (from + (to - from) * fall) as f32]);
    }
}

/// Samples a level transfer for a [`GraphStyle::Transfer`] graph:
/// `out_db(in_db)` from the floor to 0 dB on both axes.
///
/// [`GraphStyle::Transfer`]: super::types::GraphStyle::Transfer
pub fn transfer_curve(out_db: impl Fn(f64) -> f64) -> CurvePoints {
    let span = -TRANSFER_FLOOR_DB;
    (0..=GRAPH_POINTS)
        .map(|step| {
            let x = step as f64 / GRAPH_POINTS as f64;
            let level = TRANSFER_FLOOR_DB + x * span;
            let y = (out_db(level) - TRANSFER_FLOOR_DB) / span;
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// The frequency at `x` (0 to 1) of a [`GraphStyle::Response`] graph.
///
/// [`GraphStyle::Response`]: super::types::GraphStyle::Response
pub fn response_hz(x: f64) -> f64 {
    RESPONSE_MIN_HZ * (RESPONSE_MAX_HZ / RESPONSE_MIN_HZ).powf(x)
}

/// Where `hz` sits across a response graph, 0 to 1.
pub fn response_x(hz: f64) -> f64 {
    ((hz.max(RESPONSE_MIN_HZ) / RESPONSE_MIN_HZ).ln() / (RESPONSE_MAX_HZ / RESPONSE_MIN_HZ).ln())
        .clamp(0.0, 1.0)
}

/// Samples a response in decibels, `0 dB` in the middle and `range_db` at
/// the top and bottom edges.
pub fn response_curve(range_db: f64, db_at: impl Fn(f64) -> f64) -> CurvePoints {
    (0..=GRAPH_POINTS)
        .map(|step| {
            let x = step as f64 / GRAPH_POINTS as f64;
            let y = 0.5 + db_at(response_hz(x)) / (2.0 * range_db.max(f64::EPSILON));
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}

/// Samples a waveshape for a [`GraphStyle::Shape`] graph: `shape(x)` for
/// `x` from -1 to 1, output clamped to -1 to 1.
///
/// [`GraphStyle::Shape`]: super::types::GraphStyle::Shape
pub fn shape_curve(shape: impl Fn(f64) -> f64) -> CurvePoints {
    (0..=GRAPH_POINTS)
        .map(|step| {
            let x = step as f64 / GRAPH_POINTS as f64;
            let y = shape(x * 2.0 - 1.0).clamp(-1.0, 1.0);
            [x as f32, ((y + 1.0) / 2.0) as f32]
        })
        .collect()
}

/// Stems for a [`GraphStyle::Taps`] graph from `(x, height)` pairs, both 0
/// to 1.
///
/// [`GraphStyle::Taps`]: super::types::GraphStyle::Taps
pub fn tap_points(stems: impl IntoIterator<Item = (f64, f64)>) -> CurvePoints {
    stems
        .into_iter()
        .flat_map(|(x, height)| {
            let x = x.clamp(0.0, 1.0) as f32;
            [[x, 0.0], [x, height.clamp(0.0, 1.0) as f32]]
        })
        .collect()
}
