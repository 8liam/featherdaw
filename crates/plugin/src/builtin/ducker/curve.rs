//! The duck shapes: how far the volume drops at each point of a cycle.

use super::config::*;

/// A shape and its settings, ready to read at any phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DuckCurve {
    pub(super) shape: usize,
    pub(super) tension: f32,
    /// Custom points as (time, level), sorted by time.
    pub(super) points: [[f32; 2]; CUSTOM_POINTS],
}

impl Default for DuckCurve {
    fn default() -> Self {
        let mut curve = Self {
            shape: SHAPE_PUMP,
            tension: TENSION_DEFAULT as f32,
            points: POINT_DEFAULTS.map(|[time, level]| [time as f32, level as f32]),
        };
        curve.sort();
        curve
    }
}

/// `value` 0 to 1 raised to a power `tension` bends: up is a slower start.
fn bend(value: f32, base: f32, tension: f32) -> f32 {
    value
        .clamp(0.0, 1.0)
        .powf(base * (tension * TENSION_OCTAVES).exp2())
}

impl DuckCurve {
    /// Orders the custom points by time. No allocation.
    pub(super) fn sort(&mut self) {
        self.points.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    }

    /// The volume at `phase` 0 to 1: 1 is untouched, 0 is silent.
    pub(super) fn level(&self, phase: f32) -> f32 {
        let phase = phase.rem_euclid(1.0);
        let duck = match self.shape {
            SHAPE_SMOOTH => bend(
                0.5 + 0.5 * (std::f32::consts::TAU * phase).cos(),
                1.0,
                self.tension,
            ),
            SHAPE_GATE => {
                let (shortest, longest) = GATE_LIMITS;
                let length =
                    (GATE_LENGTH + GATE_TENSION_SPAN * self.tension).clamp(shortest, longest);
                if phase < length { 1.0 } else { 0.0 }
            }
            SHAPE_RAMP => bend(1.0 - phase, 1.0, self.tension),
            SHAPE_CUSTOM => return self.custom(phase),
            _ => bend(1.0 - phase / PUMP_RECOVERY, PUMP_CURVE, self.tension),
        };
        1.0 - duck
    }

    /// Straight lines through the custom points, wrapping from the last
    /// back to the first.
    fn custom(&self, phase: f32) -> f32 {
        let points = &self.points;
        let next = points.iter().position(|point| point[0] > phase);
        let [first, last] = [points[0], points[CUSTOM_POINTS - 1]];
        let (before, after) = match next {
            Some(0) => ([last[0] - 1.0, last[1]], first),
            Some(index) => (points[index - 1], points[index]),
            None => (last, [first[0] + 1.0, first[1]]),
        };
        let span = after[0] - before[0];
        let level = if span > f32::EPSILON {
            before[1] + (after[1] - before[1]) * (phase - before[0]) / span
        } else {
            after[1]
        };
        level.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_starts_down_and_stays_in_range() {
        for shape in 0..SHAPE_LABELS.len() {
            let curve = DuckCurve {
                shape,
                ..DuckCurve::default()
            };
            assert!(curve.level(0.0) < 0.05, "{shape}: {}", curve.level(0.0));
            for step in 0..=100 {
                let level = curve.level(step as f32 / 100.0);
                assert!((0.0..=1.0).contains(&level), "{shape}");
            }
        }
    }

    #[test]
    fn pump_comes_back_up_and_tension_bends_it() {
        let pump = DuckCurve::default();
        assert!((pump.level(0.9) - 1.0).abs() < 1.0e-6);
        let tight = DuckCurve {
            tension: -1.0,
            ..pump
        };
        assert!(tight.level(0.3) < pump.level(0.3));
    }

    #[test]
    fn custom_points_join_up_and_wrap() {
        let curve = DuckCurve {
            shape: SHAPE_CUSTOM,
            ..DuckCurve::default()
        };
        assert!((curve.level(0.05) - 0.175).abs() < 1.0e-4);
        // Between the last point (0.75, 1) and the first again (1, 0).
        assert!((curve.level(0.875) - 0.5).abs() < 1.0e-4);
        let late = DuckCurve {
            points: [[0.2, 0.0], [0.3, 0.5], [0.5, 1.0], [0.6, 1.0]],
            ..curve
        };
        // Before the first point it comes down from the last: (0.6, 1) to (1.2, 0).
        assert!((late.level(0.0) - 1.0 / 3.0).abs() < 1.0e-4);
        let mut shuffled = curve;
        shuffled.points.swap(0, 3);
        shuffled.sort();
        assert_eq!(shuffled, curve);
    }
}
