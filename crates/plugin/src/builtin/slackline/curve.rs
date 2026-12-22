//! Breakpoint curves over one cycle, with a tension per segment.

use super::config::{MAX_POINTS, MIN_POINTS, TENSION_EPSILON, TENSION_OCTAVES};

/// One breakpoint: `x` is the cycle phase and `y` the value, both 0 to 1,
/// then the tension of the segment that ends here, -1 to 1. Positive starts
/// slow and negative starts fast.
pub type CurvePoint = [f32; 3];

/// Why `points` cannot be a curve, or `None` when it can: 2 to 64 points,
/// `x` and `y` 0 to 1, tension -1 to 1, `x` never falling (equal `x` makes a
/// step).
pub fn curve_problem(points: &[CurvePoint]) -> Option<String> {
    if !(MIN_POINTS..=MAX_POINTS).contains(&points.len()) {
        return Some(format!(
            "a curve needs {MIN_POINTS} to {MAX_POINTS} points, got {}",
            points.len()
        ));
    }
    if let Some([x, y, _]) = points
        .iter()
        .find(|[x, y, _]| !(0.0..=1.0).contains(x) || !(0.0..=1.0).contains(y))
    {
        return Some(format!("point [{x}, {y}] is outside 0 to 1"));
    }
    if let Some([_, _, tension]) = points
        .iter()
        .find(|[_, _, tension]| !(-1.0..=1.0).contains(tension))
    {
        return Some(format!("tension {tension} is outside -1 to 1"));
    }
    points
        .windows(2)
        .find(|pair| pair[1][0] < pair[0][0])
        .map(|pair| format!("x falls from {} to {}", pair[0][0], pair[1][0]))
}

/// `points` with non-finite points dropped, values clamped, `x` sorted
/// (stable, so steps keep their order) and the count capped, or `None` when
/// too few are left.
pub(super) fn clean(points: Vec<CurvePoint>) -> Option<Vec<CurvePoint>> {
    let mut points: Vec<CurvePoint> = points
        .into_iter()
        .filter(|point| point.iter().all(|value| value.is_finite()))
        .map(|[x, y, tension]| {
            [
                x.clamp(0.0, 1.0),
                y.clamp(0.0, 1.0),
                tension.clamp(-1.0, 1.0),
            ]
        })
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    points.truncate(MAX_POINTS);
    (points.len() >= MIN_POINTS).then_some(points)
}

/// A point ready to evaluate: the tension as the power it bends by.
#[derive(Debug, Clone, Copy)]
struct Node {
    x: f64,
    y: f64,
    /// `None` for a straight segment.
    power: Option<f64>,
}

const REST: Node = Node {
    x: 0.0,
    y: 0.0,
    power: None,
};

/// A curve in fixed memory, for the audio thread and the editor. It is
/// evaluated in `f64`: across four bars an `f32` phase is coarser than a
/// frame, which would be heard as noise on a slowed-down signal.
#[derive(Debug, Clone, Copy)]
pub struct Curve {
    nodes: [Node; MAX_POINTS],
    len: usize,
}

impl Curve {
    /// The curve through `points`, which are in order; more than fit are
    /// dropped.
    pub fn new(points: &[CurvePoint]) -> Self {
        let mut nodes = [REST; MAX_POINTS];
        for (node, [x, y, tension]) in nodes.iter_mut().zip(points) {
            let tension = f64::from(*tension);
            *node = Node {
                x: f64::from(*x),
                y: f64::from(*y),
                power: (tension.abs() >= TENSION_EPSILON)
                    .then(|| (tension * TENSION_OCTAVES).exp2()),
            };
        }
        Self {
            nodes,
            len: points.len().min(MAX_POINTS),
        }
    }

    /// The value at `phase`. Before the first point and after the last the
    /// curve holds their `y`.
    pub fn value(&self, phase: f64) -> f64 {
        let nodes = &self.nodes[..self.len];
        let next = nodes.partition_point(|node| node.x <= phase);
        match (next.checked_sub(1).map(|at| nodes[at]), nodes.get(next)) {
            (None, Some(first)) => first.y,
            (Some(last), None) => last.y,
            (Some(from), Some(to)) => {
                // `from.x <= phase < to.x`, so the width is not zero.
                let t = (phase - from.x) / (to.x - from.x);
                let t = to.power.map_or(t, |power| t.powf(power));
                from.y + (to.y - from.y) * t
            }
            (None, None) => 0.0,
        }
    }
}
