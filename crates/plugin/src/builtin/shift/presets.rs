//! Preset shapes, built from small recipes. A time shape maps the cycle phase
//! to the playback position in the cycle (the diagonal plays through); a
//! volume shape maps it to a gain.

use super::shape::{Point, Shape};

/// How a time preset is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) enum TimeRecipe {
    /// Plays straight through.
    Pass,
    /// Repeats the first 1/n of the cycle n times.
    Stutter(u8),
    /// Plays at `rate` of normal speed from the cycle start.
    Slow(f32),
    /// Plays through until `from`, then slows to a halt.
    Stop { from: f32 },
    /// Starts from a halt and speeds up to `until`, then plays through.
    Start { until: f32 },
    /// Plays through until `from`, then plays the part before it backwards.
    Reverse { from: f32 },
    /// Plays each 1/n slice after the first backwards from the previous one.
    ReverseSteps(u8),
    /// Plays the first of `swings` slices, then in each later one rocks back
    /// by `depth` and forward again to catch up.
    Scratch {
        swings: u8,
        depth: f32,
        tension: f32,
    },
    /// Plays through until `from`, then repeats the 1/n slice before it.
    Roll { from: f32, n: u8 },
    /// Restarts at each boundary, so slices repeat their own first part.
    Slices(&'static [f32]),
    /// Lags behind by up to `depth`, `cycles` times, for a pitch wobble.
    Wobble { cycles: u8, depth: f32 },
    /// Half speed until `at`, then fast enough to catch up by the end.
    Drag { at: f32 },
    /// Every 1/n slice jumps back by `back` of a slice at its middle.
    Skip { n: u8, back: f32 },
}

/// How a volume preset is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) enum VolumeRecipe {
    /// Full volume.
    Open,
    /// n gates per cycle, each open for `duty` of its slot.
    Gate { n: u8, duty: f32 },
    /// Opens the gate in 16 steps where the mask bit is set, top bit first.
    Steps(u16),
    /// n ducks per cycle down to `floor`, recovering over `recover` of a slot.
    Pump { n: u8, floor: f32, recover: f32 },
    /// n ramps per cycle, rising when `up`, bent by `tension`.
    Ramp { n: u8, up: bool, tension: f32 },
    /// Open on the second half of each 1/n slot.
    Offbeat(u8),
    /// A smooth tremolo with n dips per cycle.
    Tremolo(u8),
}

/// Time presets after the Custom slot.
pub(super) const TIME_PRESETS: &[(&str, TimeRecipe)] = &[
    ("Through", TimeRecipe::Pass),
    ("Stutter 2", TimeRecipe::Stutter(2)),
    ("Stutter 3", TimeRecipe::Stutter(3)),
    ("Stutter 4", TimeRecipe::Stutter(4)),
    ("Stutter 6", TimeRecipe::Stutter(6)),
    ("Stutter 8", TimeRecipe::Stutter(8)),
    ("Stutter 12", TimeRecipe::Stutter(12)),
    ("Stutter 16", TimeRecipe::Stutter(16)),
    ("Half Speed", TimeRecipe::Slow(0.5)),
    ("Third Speed", TimeRecipe::Slow(1.0 / 3.0)),
    ("Quarter Speed", TimeRecipe::Slow(0.25)),
    ("Three Quarter Speed", TimeRecipe::Slow(0.75)),
    ("Tape Halt", TimeRecipe::Stop { from: 0.0 }),
    ("Halt Late", TimeRecipe::Stop { from: 0.5 }),
    ("Halt Last Beat", TimeRecipe::Stop { from: 0.75 }),
    ("Spin Up", TimeRecipe::Start { until: 1.0 }),
    ("Spin Up Fast", TimeRecipe::Start { until: 0.25 }),
    ("Backspin Half", TimeRecipe::Reverse { from: 0.5 }),
    ("Backspin End", TimeRecipe::Reverse { from: 0.75 }),
    ("Backspin Tail", TimeRecipe::Reverse { from: 0.875 }),
    ("Mirror Steps 4", TimeRecipe::ReverseSteps(4)),
    ("Mirror Steps 8", TimeRecipe::ReverseSteps(8)),
    (
        "Rock 2",
        TimeRecipe::Scratch {
            swings: 2,
            depth: 0.25,
            tension: 0.0,
        },
    ),
    (
        "Rock 4",
        TimeRecipe::Scratch {
            swings: 4,
            depth: 0.125,
            tension: 0.0,
        },
    ),
    (
        "Rock Soft",
        TimeRecipe::Scratch {
            swings: 4,
            depth: 0.125,
            tension: 0.5,
        },
    ),
    (
        "Rock Fast",
        TimeRecipe::Scratch {
            swings: 8,
            depth: 0.0625,
            tension: -0.3,
        },
    ),
    ("Roll 1/8", TimeRecipe::Roll { from: 0.5, n: 8 }),
    ("Roll 1/16", TimeRecipe::Roll { from: 0.5, n: 16 }),
    ("Roll End 1/16", TimeRecipe::Roll { from: 0.75, n: 16 }),
    ("Roll End 1/32", TimeRecipe::Roll { from: 0.75, n: 32 }),
    (
        "Build Up",
        TimeRecipe::Slices(&[0.0, 0.5, 0.75, 0.875, 0.9375, 1.0]),
    ),
    (
        "Wind Down",
        TimeRecipe::Slices(&[0.0, 0.0625, 0.125, 0.25, 0.5, 1.0]),
    ),
    (
        "Uneven Slices",
        TimeRecipe::Slices(&[0.0, 0.375, 0.75, 1.0]),
    ),
    (
        "Wobble Slow",
        TimeRecipe::Wobble {
            cycles: 2,
            depth: 0.01,
        },
    ),
    (
        "Wobble Fast",
        TimeRecipe::Wobble {
            cycles: 8,
            depth: 0.002,
        },
    ),
    ("Drag", TimeRecipe::Drag { at: 0.5 }),
    ("Drag Long", TimeRecipe::Drag { at: 0.75 }),
    ("Skip 4", TimeRecipe::Skip { n: 4, back: 0.5 }),
    ("Skip 8", TimeRecipe::Skip { n: 8, back: 0.5 }),
];

/// Volume presets after the Custom slot.
pub(super) const VOLUME_PRESETS: &[(&str, VolumeRecipe)] = &[
    ("Open", VolumeRecipe::Open),
    ("Gate 2", VolumeRecipe::Gate { n: 2, duty: 0.5 }),
    ("Gate 4", VolumeRecipe::Gate { n: 4, duty: 0.5 }),
    ("Gate 8", VolumeRecipe::Gate { n: 8, duty: 0.5 }),
    ("Gate 16", VolumeRecipe::Gate { n: 16, duty: 0.5 }),
    ("Gate 3", VolumeRecipe::Gate { n: 3, duty: 0.5 }),
    ("Gate 6", VolumeRecipe::Gate { n: 6, duty: 0.5 }),
    ("Short 4", VolumeRecipe::Gate { n: 4, duty: 0.25 }),
    ("Short 8", VolumeRecipe::Gate { n: 8, duty: 0.25 }),
    ("Short 16", VolumeRecipe::Gate { n: 16, duty: 0.25 }),
    ("Long 4", VolumeRecipe::Gate { n: 4, duty: 0.75 }),
    ("Long 8", VolumeRecipe::Gate { n: 8, duty: 0.75 }),
    ("Long 16", VolumeRecipe::Gate { n: 16, duty: 0.75 }),
    ("Chop A", VolumeRecipe::Steps(0b1011_0110_1101_1010)),
    ("Chop B", VolumeRecipe::Steps(0b1110_1110_1010_1100)),
    ("Chop C", VolumeRecipe::Steps(0b1001_0010_0100_1001)),
    ("Chop D", VolumeRecipe::Steps(0b1101_1011_0110_1111)),
    ("Chop E", VolumeRecipe::Steps(0b1111_0000_1100_1010)),
    ("Chop F", VolumeRecipe::Steps(0b1010_1011_1010_1110)),
    ("Chop G", VolumeRecipe::Steps(0b1100_1100_1110_1000)),
    ("Chop H", VolumeRecipe::Steps(0b1011_1011_1011_0101)),
    ("Chop I", VolumeRecipe::Steps(0b1000_1010_0010_1011)),
    ("Chop J", VolumeRecipe::Steps(0b1111_1101_0111_0110)),
    (
        "Duck 1",
        VolumeRecipe::Pump {
            n: 1,
            floor: 0.0,
            recover: 0.4,
        },
    ),
    (
        "Duck 2",
        VolumeRecipe::Pump {
            n: 2,
            floor: 0.0,
            recover: 0.4,
        },
    ),
    (
        "Duck 4",
        VolumeRecipe::Pump {
            n: 4,
            floor: 0.0,
            recover: 0.45,
        },
    ),
    (
        "Duck 8",
        VolumeRecipe::Pump {
            n: 8,
            floor: 0.0,
            recover: 0.5,
        },
    ),
    (
        "Duck 4 Light",
        VolumeRecipe::Pump {
            n: 4,
            floor: 0.5,
            recover: 0.35,
        },
    ),
    (
        "Duck 4 Long",
        VolumeRecipe::Pump {
            n: 4,
            floor: 0.1,
            recover: 0.8,
        },
    ),
    (
        "Fade In",
        VolumeRecipe::Ramp {
            n: 1,
            up: true,
            tension: 0.3,
        },
    ),
    (
        "Fade Out",
        VolumeRecipe::Ramp {
            n: 1,
            up: false,
            tension: -0.3,
        },
    ),
    (
        "Swell 4",
        VolumeRecipe::Ramp {
            n: 4,
            up: true,
            tension: 0.5,
        },
    ),
    (
        "Swell 8",
        VolumeRecipe::Ramp {
            n: 8,
            up: true,
            tension: 0.5,
        },
    ),
    (
        "Decay 4",
        VolumeRecipe::Ramp {
            n: 4,
            up: false,
            tension: -0.5,
        },
    ),
    (
        "Decay 8",
        VolumeRecipe::Ramp {
            n: 8,
            up: false,
            tension: -0.5,
        },
    ),
    ("Offbeat 4", VolumeRecipe::Offbeat(4)),
    ("Offbeat 8", VolumeRecipe::Offbeat(8)),
    ("Tremolo 4", VolumeRecipe::Tremolo(4)),
    ("Tremolo 8", VolumeRecipe::Tremolo(8)),
];

/// Points a tremolo or wobble uses per cycle of its wave.
const WAVE_POINTS: usize = 6;

/// Draws a time preset into `shape`.
pub(super) fn time_shape(recipe: TimeRecipe, shape: &mut Shape) {
    shape.clear();
    match recipe {
        TimeRecipe::Pass => diagonal(shape, 0.0, 1.0),
        TimeRecipe::Stutter(n) => {
            let width = 1.0 / f32::from(n.max(1));
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                shape.push(Point::new(start, 0.0));
                shape.push(Point::new(start + width, width));
            }
        }
        TimeRecipe::Slow(rate) => {
            shape.push(Point::new(0.0, 0.0));
            shape.push(Point::new(1.0, rate));
        }
        TimeRecipe::Stop { from } => {
            diagonal(shape, 0.0, from);
            // Slope 1 at `from`, falling to 0 at the end: half the remaining span.
            shape.push(Point::bent(1.0, from + (1.0 - from) * 0.5, -0.42));
        }
        TimeRecipe::Start { until } => {
            shape.push(Point::new(0.0, 0.0));
            shape.push(Point::bent(until, until * 0.5, 0.42));
            if until < 1.0 {
                // Then play on at normal speed from where the spin-up left off.
                shape.push(Point::new(1.0, 1.0 - until * 0.5));
            }
        }
        TimeRecipe::Reverse { from } => {
            diagonal(shape, 0.0, from);
            let span = 1.0 - from;
            shape.push(Point::new(1.0, (from - span).max(0.0)));
        }
        TimeRecipe::ReverseSteps(n) => {
            let width = 1.0 / f32::from(n.max(1));
            diagonal(shape, 0.0, width);
            for slot in 1..n.max(1) {
                let start = f32::from(slot) * width;
                shape.push(Point::new(start, start));
                shape.push(Point::new(start + width, start - width));
            }
        }
        TimeRecipe::Scratch {
            swings,
            depth,
            tension,
        } => {
            let swings = swings.max(1);
            let width = 1.0 / f32::from(swings);
            diagonal(shape, 0.0, width);
            for swing in 1..swings {
                let start = f32::from(swing) * width;
                let half = width * 0.5;
                // Back by `depth`, then forward to where it would have been.
                shape.push(Point::bent(start + half, (start - depth).max(0.0), tension));
                shape.push(Point::bent(start + width, start + width, -tension));
            }
        }
        TimeRecipe::Roll { from, n } => {
            let width = 1.0 / f32::from(n.max(1));
            let base = (from - width).max(0.0);
            diagonal(shape, 0.0, from);
            let mut start = from;
            while start < 1.0 - width * 0.5 {
                shape.push(Point::new(start, base));
                shape.push(Point::new(start + width, base + width));
                start += width;
            }
        }
        TimeRecipe::Slices(bounds) => {
            for pair in bounds.windows(2) {
                shape.push(Point::new(pair[0], 0.0));
                shape.push(Point::new(pair[1], pair[1] - pair[0]));
            }
        }
        TimeRecipe::Wobble { cycles, depth } => {
            let steps = usize::from(cycles.max(1)) * WAVE_POINTS;
            for step in 0..=steps {
                let x = step as f32 / steps as f32;
                let wave = 1.0 - (x * f32::from(cycles) * std::f32::consts::TAU).cos();
                shape.push(Point::new(x, (x - depth * 0.5 * wave).max(0.0)));
            }
        }
        TimeRecipe::Drag { at } => {
            shape.push(Point::new(0.0, 0.0));
            shape.push(Point::new(at, at * 0.5));
            shape.push(Point::bent(1.0, 1.0, 0.4));
        }
        TimeRecipe::Skip { n, back } => {
            let width = 1.0 / f32::from(n.max(1));
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                let middle = start + width * 0.5;
                shape.push(Point::new(start, start));
                shape.push(Point::new(middle, middle));
                shape.push(Point::new(middle, middle - width * back));
                shape.push(Point::new(start + width, start + width * (1.0 - back)));
            }
        }
    }
}

/// Draws a volume preset into `shape`.
pub(super) fn volume_shape(recipe: VolumeRecipe, shape: &mut Shape) {
    shape.clear();
    match recipe {
        VolumeRecipe::Open => {
            shape.push(Point::new(0.0, 1.0));
            shape.push(Point::new(1.0, 1.0));
        }
        VolumeRecipe::Gate { n, duty } => {
            let width = 1.0 / f32::from(n.max(1));
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                step(shape, start, start + width * duty, 1.0);
                step(shape, start + width * duty, start + width, 0.0);
            }
        }
        VolumeRecipe::Steps(mask) => {
            const STEPS: u16 = 16;
            let width = 1.0 / f32::from(STEPS);
            for index in 0..STEPS {
                let on = (mask >> (STEPS - 1 - index)) & 1 == 1;
                let start = f32::from(index) * width;
                step(shape, start, start + width, if on { 1.0 } else { 0.0 });
            }
        }
        VolumeRecipe::Pump { n, floor, recover } => {
            let width = 1.0 / f32::from(n.max(1));
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                shape.push(Point::new(start, floor));
                shape.push(Point::bent(start + width * recover, 1.0, -0.4));
                shape.push(Point::new(start + width, 1.0));
            }
        }
        VolumeRecipe::Ramp { n, up, tension } => {
            let width = 1.0 / f32::from(n.max(1));
            let (from, to) = if up { (0.0, 1.0) } else { (1.0, 0.0) };
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                shape.push(Point::new(start, from));
                shape.push(Point::bent(start + width, to, tension));
            }
        }
        VolumeRecipe::Offbeat(n) => {
            let width = 1.0 / f32::from(n.max(1));
            for slot in 0..n.max(1) {
                let start = f32::from(slot) * width;
                step(shape, start, start + width * 0.5, 0.0);
                step(shape, start + width * 0.5, start + width, 1.0);
            }
        }
        VolumeRecipe::Tremolo(n) => {
            let steps = usize::from(n.max(1)) * WAVE_POINTS;
            for index in 0..=steps {
                let x = index as f32 / steps as f32;
                let wave = (x * f32::from(n) * std::f32::consts::TAU).cos();
                shape.push(Point::new(x, 0.5 + 0.5 * wave));
            }
        }
    }
}

/// A straight run at normal speed from `from` to `to`.
fn diagonal(shape: &mut Shape, from: f32, to: f32) {
    shape.push(Point::new(from, from));
    shape.push(Point::new(to, to));
}

/// A flat run at `level` from `from` to `to`, joined to the run before it by a
/// vertical step.
fn step(shape: &mut Shape, from: f32, to: f32, level: f32) {
    shape.push(Point::new(from, level));
    shape.push(Point::new(to, level));
}
