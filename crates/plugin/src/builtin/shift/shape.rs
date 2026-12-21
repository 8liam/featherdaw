//! Breakpoint curves over one cycle, stored in fixed arrays.

use super::config::{SHAPE_CAPACITY, TENSION_EPSILON, TENSION_OCTAVES};

/// One breakpoint. `x` is the cycle phase 0 to 1, `y` the value 0 to 1, and
/// `tension` bends the segment that ends at this point, -1 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::builtin) struct Point {
    pub(in crate::builtin) x: f32,
    pub(in crate::builtin) y: f32,
    pub(in crate::builtin) tension: f32,
}

impl Point {
    pub(in crate::builtin) const fn new(x: f32, y: f32) -> Self {
        Self { x, y, tension: 0.0 }
    }

    pub(in crate::builtin) const fn bent(x: f32, y: f32, tension: f32) -> Self {
        Self { x, y, tension }
    }
}

/// A curve of up to `SHAPE_CAPACITY` points with rising `x`. Equal `x` makes
/// a vertical step. Before the first point the curve holds its `y`, and after
/// the last point too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::builtin) struct Shape {
    points: [Point; SHAPE_CAPACITY],
    len: usize,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            points: [Point::default(); SHAPE_CAPACITY],
            len: 0,
        }
    }
}

impl Shape {
    /// Appends a point. Points past the capacity are dropped, and `x` never
    /// goes below the previous point's.
    pub(in crate::builtin) fn push(&mut self, point: Point) {
        if self.len == SHAPE_CAPACITY {
            return;
        }
        let floor = self.last().map_or(0.0, |last| last.x);
        self.points[self.len] = Point {
            x: point.x.clamp(floor, 1.0),
            y: point.y.clamp(0.0, 1.0),
            tension: point.tension.clamp(-1.0, 1.0),
        };
        self.len += 1;
    }

    pub(in crate::builtin) fn clear(&mut self) {
        self.len = 0;
    }

    pub(in crate::builtin) fn points(&self) -> &[Point] {
        &self.points[..self.len]
    }

    fn last(&self) -> Option<Point> {
        self.points().last().copied()
    }

    /// The curve at `phase`, with `extra` tension added to every segment.
    pub(in crate::builtin) fn value(&self, phase: f32, extra: f32) -> f32 {
        let points = self.points();
        let next = points.partition_point(|point| point.x <= phase);
        match (next.checked_sub(1).map(|at| points[at]), points.get(next)) {
            (None, Some(first)) => first.y,
            (Some(last), None) => last.y,
            (Some(from), Some(to)) => {
                let width = to.x - from.x;
                let t = if width > 0.0 {
                    (phase - from.x) / width
                } else {
                    1.0
                };
                let t = bend(t.clamp(0.0, 1.0), (to.tension + extra).clamp(-1.0, 1.0));
                from.y + (to.y - from.y) * t
            }
            (None, None) => 0.0,
        }
    }
}

/// `t` bent by `tension`: positive starts slow, negative starts fast.
fn bend(t: f32, tension: f32) -> f32 {
    if tension.abs() < TENSION_EPSILON {
        t
    } else {
        t.powf((tension * TENSION_OCTAVES).exp2())
    }
}
