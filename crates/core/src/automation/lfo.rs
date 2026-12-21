//! FL's automation LFO tool: fills a stretch of an envelope with a wave
//! drawn from points and curve shapes, so the envelope plays it exactly.

use std::f64::consts::TAU;

use super::types::{AutomationPoint, CurveShape};
use crate::config::{AUTOMATION_LFO_MIN_PERIOD, PPQ};
use crate::controller::LfoShape;
use crate::time::Tick;

/// An LFO fill's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoFill {
    /// Wave shape.
    pub shape: LfoShape,
    /// Cycle length in beats (quarter notes).
    pub rate: f64,
    /// Distance between the bottom and the top, 0.0 to 1.0.
    pub amplitude: f32,
    /// Value the wave swings around, 0.0 to 1.0.
    pub center: f32,
    /// Where in its cycle the wave starts, 0.0 to 1.0. Zero starts a sine
    /// at its center, rising.
    pub phase: f64,
    /// Bend of each segment, -1.0 to 1.0. A sine with tension becomes a
    /// double curve.
    pub tension: f32,
}

impl LfoFill {
    /// Cycle length in ticks, never under the shortest a fill draws.
    pub fn period(&self) -> f64 {
        (self.rate * f64::from(PPQ)).max(AUTOMATION_LFO_MIN_PERIOD)
    }

    /// The wave, -1.0 to 1.0, at `cycle` cycles from its zero.
    fn wave(&self, cycle: f64) -> f64 {
        let part = cycle.rem_euclid(1.0);
        match self.shape {
            LfoShape::Sine => (TAU * part).sin(),
            LfoShape::Triangle if part < 0.25 => part * 4.0,
            LfoShape::Triangle if part < 0.75 => 2.0 - part * 4.0,
            LfoShape::Triangle => part * 4.0 - 4.0,
            LfoShape::Square if part < 0.5 => 1.0,
            LfoShape::Square => -1.0,
            LfoShape::Saw => part * 2.0 - 1.0,
        }
    }

    /// Envelope value of a wave value.
    fn level(&self, wave: f64) -> f32 {
        let swing = f64::from(self.amplitude.clamp(0.0, 1.0)) * 0.5;
        (f64::from(self.center) + swing * wave).clamp(0.0, 1.0) as f32
    }

    /// The exact envelope value `time` ticks into the fill.
    pub fn value(&self, time: f64) -> f32 {
        self.level(self.wave(time / self.period() + self.phase))
    }

    /// Shape and tension of every segment the fill draws.
    fn segment(&self) -> (CurveShape, f32) {
        let tension = self.tension.clamp(-1.0, 1.0);
        match self.shape {
            LfoShape::Sine if tension == 0.0 => (CurveShape::Smooth, 0.0),
            LfoShape::Sine => (CurveShape::DoubleCurve, tension),
            LfoShape::Triangle | LfoShape::Saw => (CurveShape::Single, tension),
            LfoShape::Square => (CurveShape::Hold, 0.0),
        }
    }

    /// Cycle position of the first feature, the spacing between features,
    /// and the wave just after feature `index`. Features are the peaks of
    /// a sine or triangle, the edges of a square and the drops of a saw.
    fn features(&self) -> (f64, f64, fn(i64) -> f64) {
        let alternate = |index: i64| if index % 2 == 0 { 1.0 } else { -1.0 };
        match self.shape {
            LfoShape::Sine | LfoShape::Triangle => (0.25, 0.5, alternate),
            LfoShape::Square => (0.0, 0.5, alternate),
            LfoShape::Saw => (0.0, 1.0, |_| -1.0),
        }
    }

    /// Points that draw the wave from `start` to `end`, times from the
    /// envelope start. Empty when `end` is not after `start`.
    pub fn points(&self, start: Tick, end: Tick) -> Vec<AutomationPoint> {
        let length = end.0.saturating_sub(start.0);
        if length == 0 {
            return Vec::new();
        }
        let (shape, tension) = self.segment();
        let point = |time: u64, value: f32| AutomationPoint {
            time: Tick(start.0 + time),
            value,
            shape,
            tension,
        };
        let period = self.period();
        let (first, spacing, after) = self.features();
        let mut points = vec![point(0, self.value(0.0))];
        let mut index = ((self.phase - first) / spacing).floor() as i64;
        loop {
            let feature = index;
            index += 1;
            let time = ((first + feature as f64 * spacing - self.phase) * period).round();
            if time <= 0.0 {
                continue;
            }
            if time >= length as f64 {
                break;
            }
            let time = time as u64;
            if self.shape == LfoShape::Saw {
                points.push(point(time, self.level(1.0)));
            }
            points.push(point(time, self.level(after(feature.rem_euclid(2)))));
        }
        let last = match self.shape {
            // A square holds into the end; a saw that ends on a drop rises
            // to its top there.
            LfoShape::Square => points.last().map_or(0.0, |point| point.value),
            LfoShape::Saw if self.value(length as f64) == self.level(-1.0) => self.level(1.0),
            _ => self.value(length as f64),
        };
        points.push(point(length, last));
        points
    }
}

/// `points` with the stretch from `start` to `end` replaced by an LFO
/// fill. Points outside it stay.
pub fn fill_lfo(
    points: &[AutomationPoint],
    start: Tick,
    end: Tick,
    lfo: &LfoFill,
) -> Vec<AutomationPoint> {
    let before = points.iter().filter(|point| point.time < start);
    let after = points.iter().filter(|point| point.time > end);
    before
        .copied()
        .chain(lfo.points(start, end))
        .chain(after.copied())
        .collect()
}
