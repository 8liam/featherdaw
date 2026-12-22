//! The factory curves. Projects save only the slots they change, so these
//! must never change or move.
//!
//! Time curves are written as offsets: how far behind live playback reads,
//! in cycles. An offset that holds plays at normal speed, one that grows as
//! fast as the cycle stops, twice as fast reverses, and a shrinking one
//! plays faster than normal.

use std::f64::consts::{PI, TAU};

use super::config::SLOT_COUNT;
use super::curve::CurvePoint;

type Points = Vec<CurvePoint>;
/// A slot's name, for the docs and the tests, and how to draw it.
pub(super) type Named = (&'static str, fn() -> Points);

/// Tension that bends a segment into a square law, `t^2`.
const SQUARE: f32 = 1.0 / 3.0;
/// Points drawn along each sampled brake and each scratch stroke.
const BRAKE_POINTS: usize = 12;
const STROKE_POINTS: usize = 6;
/// Beats and steps in a cycle, when it is one 4/4 bar long.
const BEATS: usize = 4;
const STEPS: usize = 16;

/// A time point `offset` cycles behind live, or live where a scratch would
/// overtake it.
fn back(x: f64, offset: f64) -> CurvePoint {
    [x as f32, (1.0 - offset.max(0.0)) as f32, 0.0]
}

/// Live playback all the way.
fn straight() -> Points {
    vec![back(0.0, 0.0), back(1.0, 0.0)]
}

/// The offset grows from 0 to `depth` over each of `count` equal parts.
fn slides(count: usize, depth: f64) -> Points {
    let width = 1.0 / count as f64;
    (0..count)
        .flat_map(|part| {
            let x = part as f64 * width;
            [back(x, 0.0), back(x + width, depth)]
        })
        .collect()
}

/// Repeats, as `(start, end, from)`: between the first two the sound that
/// started at `from` plays. Live playback fills the rest.
fn repeats(parts: &[(f64, f64, f64)]) -> Points {
    let mut points = vec![back(0.0, 0.0)];
    let mut at = 0.0;
    for (start, end, from) in parts {
        if *start > at {
            points.extend([back(at, 0.0), back(*start, 0.0)]);
        }
        points.extend([back(*start, start - from), back(*end, start - from)]);
        at = *end;
    }
    if at < 1.0 {
        points.extend([back(at, 0.0), back(1.0, 0.0)]);
    }
    points.dedup();
    points
}

/// Equal repeats of `width` over the whole cycle, taking a new sound every
/// `per` of them.
fn rolls(width: f64, per: usize) -> Points {
    let count = (1.0 / width).round() as usize;
    let parts: Vec<_> = (0..count)
        .map(|part| {
            let from = (part / per * per) as f64 * width;
            (part as f64 * width, (part + 1) as f64 * width, from)
        })
        .collect();
    repeats(&parts)
}

/// Live until `start`, then slowing evenly to a stop at the end of the cycle.
fn tape_stop(start: f64) -> Points {
    let depth = (1.0 - start) / 2.0;
    let [x, y, _] = back(1.0, depth);
    vec![back(0.0, 0.0), back(start, 0.0), [x, y, SQUARE]]
}

/// Live until `start`, then a platter braking: most of the speed goes at
/// once and the rest drags, so speed falls as `(1 - t)^3`.
fn vinyl_brake(start: f64) -> Points {
    let width = 1.0 - start;
    let mut points = vec![back(0.0, 0.0)];
    points.extend((0..=BRAKE_POINTS).map(|step| {
        let t = step as f64 / BRAKE_POINTS as f64;
        let played = (1.0 - (1.0 - t).powi(4)) / 4.0;
        back(start + width * t, width * (t - played))
    }));
    points
}

/// Playback from a standstill up to double speed, live again at the end.
fn spin_up() -> Points {
    (0..=BRAKE_POINTS)
        .map(|step| {
            let x = step as f64 / BRAKE_POINTS as f64;
            back(x, x - x * x)
        })
        .collect()
}

/// A record moved by hand from `start`: each stroke is its width and where
/// in the cycle it leaves the record. Strokes start and stop at rest.
fn scratch(start: f64, strokes: &[(f64, f64)]) -> Points {
    let (mut x, mut position) = (start, start);
    let mut points = straight();
    points.truncate(1);
    points.push(back(start, 0.0));
    for (width, target) in strokes {
        points.extend((1..=STROKE_POINTS).map(|step| {
            let t = step as f64 / STROKE_POINTS as f64;
            let at = position + (target - position) * (1.0 - (PI * t).cos()) / 2.0;
            let x = x + width * t;
            back(x, x - at)
        }));
        x += width;
        position = *target;
    }
    points.dedup();
    points
}

/// Eighth-note strokes, forward and back over the same half beat.
fn baby_scratch() -> Points {
    let eighth = 1.0 / 8.0;
    let strokes: Vec<_> = (0..2 * BEATS)
        .map(|stroke| (eighth, if stroke % 2 == 0 { eighth } else { 0.0 }))
        .collect();
    scratch(0.0, &strokes)
}

/// A pitch wobble of about 40 cents either way, once a beat.
fn warble() -> Points {
    const DEPTH: f64 = 0.001;
    let count = 2 * STEPS;
    (0..=count)
        .map(|step| {
            let x = step as f64 / count as f64;
            back(x, DEPTH * (1.0 - (TAU * BEATS as f64 * x).cos()))
        })
        .collect()
}

/// The time slots.
pub(super) const TIME: [Named; 30] = [
    ("Straight", straight),
    ("Half-time", || slides(1, 0.5)),
    ("Half-time, twice", || slides(2, 0.25)),
    ("Two-thirds speed", || slides(1, 1.0 / 3.0)),
    ("Quarter speed", || slides(1, 0.75)),
    ("Tape stop", || tape_stop(0.0)),
    ("Tape stop, second half", || tape_stop(0.5)),
    ("Tape stop, last beat", || tape_stop(0.75)),
    ("Vinyl brake", || vinyl_brake(0.5)),
    ("Vinyl brake, last beat", || vinyl_brake(0.75)),
    ("Spin up", spin_up),
    ("Reverse halves", || slides(2, 1.0)),
    ("Reverse tail", || {
        vec![back(0.0, 0.0), back(0.5, 0.0), back(1.0, 1.0)]
    }),
    ("Reverse last beat", || {
        vec![back(0.0, 0.0), back(0.75, 0.0), back(1.0, 0.5)]
    }),
    ("Reverse beats", || slides(BEATS, 0.5)),
    ("Repeat halves", || rolls(1.0 / 2.0, 2)),
    ("Repeat quarters", || rolls(1.0 / 4.0, 4)),
    ("Repeat eighths", || rolls(1.0 / 8.0, 8)),
    ("Triplet stutter", || rolls(1.0 / 12.0, 3)),
    ("Triplet stutter, half bar", || rolls(1.0 / 12.0, 6)),
    ("Sixteenth stutter", || rolls(1.0 / 16.0, 4)),
    ("Thirty-second roll, last beat", || {
        let width = 1.0 / 32.0;
        let parts: Vec<_> = (0..8)
            .map(|part| {
                let start = 0.75 + part as f64 * width;
                (start, start + width, 0.75)
            })
            .collect();
        repeats(&parts)
    }),
    ("Build roll", || {
        let mut parts = Vec::new();
        for (from, end, width) in [
            (0.25, 0.5, 1.0 / 8.0),
            (0.5, 0.75, 1.0 / 16.0),
            (0.75, 1.0, 1.0 / 32.0),
        ] {
            let count = ((end - from) / width) as usize;
            parts.extend((0..count).map(|part| {
                let start = from + part as f64 * width;
                (start, start + width, from)
            }));
        }
        repeats(&parts)
    }),
    ("3-3-2 chop", || {
        let step = 1.0 / STEPS as f64;
        let parts = [0.0, 0.5].map(|half| {
            [(0.0, 3.0), (3.0, 6.0), (6.0, 8.0)]
                .map(|(start, end)| (half + start * step, half + end * step, half))
        });
        repeats(parts.as_flattened())
    }),
    ("Scratch", baby_scratch),
    ("Scratch, long and short", || {
        let sixteenth = 1.0 / 16.0;
        scratch(
            0.0,
            &[
                (3.0 * sixteenth, 3.0 * sixteenth),
                (sixteenth, 0.0),
                (2.0 * sixteenth, 2.0 * sixteenth),
                (sixteenth, sixteenth),
                (sixteenth, 2.0 * sixteenth),
                (2.0 * sixteenth, 0.0),
                (4.0 * sixteenth, 4.0 * sixteenth),
                (2.0 * sixteenth, 0.0),
            ],
        )
    }),
    ("Scratch, second half", || {
        let eighth = 1.0 / 8.0;
        scratch(
            0.5,
            &[
                (eighth, 0.5 + eighth),
                (eighth, 0.5),
                (eighth / 2.0, 0.5 + eighth / 2.0),
                (eighth / 2.0, 0.5),
                (eighth, 0.5 + eighth),
            ],
        )
    }),
    ("Double time", || {
        [0.0, 0.5]
            .into_iter()
            .flat_map(|half| [back(half, 0.5), back(half + 0.5, 0.0)])
            .collect()
    }),
    ("An eighth late", || {
        vec![back(0.0, 1.0 / 8.0), back(1.0, 1.0 / 8.0)]
    }),
    ("Warble", warble),
];

/// Full volume all the way.
fn full() -> Points {
    vec![[0.0, 1.0, 0.0], [1.0, 1.0, 0.0]]
}

/// Dips to `floor` at each of `hits` and back to full `width` later, on a
/// curve of `tension`.
fn pump(hits: &[f64], floor: f32, width: f64, tension: f32) -> Points {
    let mut points = Vec::new();
    for (index, hit) in hits.iter().enumerate() {
        let next = hits.get(index + 1).copied().unwrap_or(1.0);
        points.extend([
            [*hit as f32, floor, 0.0],
            [(hit + width).min(next) as f32, 1.0, tension],
            [next as f32, 1.0, 0.0],
        ]);
    }
    points
}

/// The starts of `count` equal parts.
fn grid(count: usize) -> Vec<f64> {
    (0..count).map(|part| part as f64 / count as f64).collect()
}

/// Open for `open` of each step marked `x`, shut elsewhere.
fn gate(pattern: &str, open: f64) -> Points {
    let width = 1.0 / pattern.len().max(1) as f64;
    let mut points = vec![[0.0, 0.0, 0.0]];
    for (step, _) in pattern
        .bytes()
        .enumerate()
        .filter(|(_, mark)| *mark == b'x')
    {
        let start = step as f64 * width;
        let (start, end) = (start as f32, (start + width * open) as f32);
        // A step that starts where the last one ended joins it.
        if points
            .last()
            .is_some_and(|[x, y, _]| *y == 0.0 && *x == start && points.len() > 1)
            && open >= 1.0
        {
            points.truncate(points.len() - 2);
        } else {
            points.extend([[start, 0.0, 0.0], [start, 1.0, 0.0]]);
        }
        points.extend([[end, 1.0, 0.0], [end, 0.0, 0.0]]);
    }
    points.push([1.0, 0.0, 0.0]);
    points.dedup();
    if points.get(1).is_some_and(|[x, _, _]| *x == 0.0) {
        points.remove(0);
    }
    points
}

/// From `from` to `to` over each of `count` parts, bent by `tension`.
fn ramps(count: usize, from: f32, to: f32, tension: f32) -> Points {
    grid(count)
        .into_iter()
        .flat_map(|start| {
            let end = start + 1.0 / count as f64;
            [[start as f32, from, 0.0], [end as f32, to, tension]]
        })
        .collect()
}

/// A smooth dip to `floor` in the middle of each of `count` parts.
fn tremolo(count: usize, floor: f32) -> Points {
    let steps = count * 6;
    (0..=steps)
        .map(|step| {
            let x = step as f64 / steps as f64;
            let dip = (1.0 - (TAU * count as f64 * x).cos()) / 2.0;
            [x as f32, 1.0 - (1.0 - floor) * dip as f32, 0.0]
        })
        .collect()
}

/// Full until `at`, then silent.
fn cut(at: f32) -> Points {
    vec![
        [0.0, 1.0, 0.0],
        [at, 1.0, 0.0],
        [at, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    ]
}

/// The volume slots.
pub(super) const VOLUME: [Named; 30] = [
    ("Full", full),
    ("Pump", || pump(&grid(BEATS), 0.2, 0.17, -0.1)),
    ("808 pump", || pump(&grid(BEATS), 0.0, 0.2, 0.25)),
    ("Pump on 1 and 3", || pump(&grid(2), 0.0, 0.25, 0.2)),
    ("Pump 3-3-2", || {
        pump(&[0.0, 0.1875, 0.375, 0.5, 0.6875, 0.875], 0.1, 0.11, 0.0)
    }),
    ("Gate sixteenths", || gate("xxxxxxxxxxxxxxxx", 0.5)),
    ("Trance gate", || gate("x.xx.xx.x.xx.xxx", 0.75)),
    ("Trance gate, syncopated", || gate("x..x..x.x..x.xx.", 0.75)),
    ("Gate eighths", || gate("xxxxxxxx", 0.5)),
    ("Gate off-beats", || gate(".x.x.x.x", 1.0)),
    ("Gate triplets", || gate("xxxxxxxxxxxx", 0.6)),
    ("Gate quarters", || gate("xxxx", 0.5)),
    ("Fade in", || ramps(1, 0.0, 1.0, 0.0)),
    ("Fade out", || ramps(1, 1.0, 0.0, 0.0)),
    ("Swell", || ramps(1, 0.0, 1.0, SQUARE)),
    ("Swell tail", || {
        vec![
            [0.0, 1.0, 0.0],
            [0.5, 1.0, 0.0],
            [0.5, 0.05, 0.0],
            [1.0, 1.0, SQUARE],
        ]
    }),
    ("Swell halves", || ramps(2, 0.0, 1.0, SQUARE)),
    ("Swell beats", || ramps(BEATS, 0.0, 1.0, SQUARE)),
    ("Stop tail", || {
        vec![[0.0, 1.0, 0.0], [0.85, 1.0, 0.0], [1.0, 0.0, 0.0]]
    }),
    ("Cut last eighth", || cut(0.875)),
    ("Cut last beat", || cut(0.75)),
    ("Cut second half", || cut(0.5)),
    ("Tremolo quarters", || tremolo(BEATS, 0.2)),
    ("Tremolo eighths", || tremolo(8, 0.2)),
    ("Tremolo triplets", || tremolo(6, 0.2)),
    ("Plucks eighths", || ramps(8, 1.0, 0.0, -SQUARE)),
    ("Plucks sixteenths", || ramps(STEPS, 1.0, 0.0, -SQUARE)),
    ("Scratch cuts", || gate("xx.xx.xxxx.xx.xx", 1.0)),
    ("Transformer", || gate("xxx.xxx.x.x.xxx.", 0.6)),
    ("Build", || vec![[0.0, 0.4, 0.0], [1.0, 1.0, SQUARE]]),
];

fn build(named: &[Named], rest: fn() -> Points) -> Vec<Points> {
    let mut slots: Vec<Points> = named.iter().map(|(_, build)| build()).collect();
    slots.resize_with(SLOT_COUNT, rest);
    slots
}

/// The factory time bank: the named slots, then straight ones to draw on.
pub(super) fn time_curves() -> Vec<Points> {
    build(&TIME, straight)
}

/// The factory volume bank: the named slots, then full ones to draw on.
pub(super) fn volume_curves() -> Vec<Points> {
    build(&VOLUME, full)
}
