//! Reelcut's saved patterns: sixteen pairs of breakpoint curves, kept in the
//! processor's blob as JSON. An empty blob is the factory bank, so a new
//! instance and an old project without patterns load the same.

use serde::{Deserialize, Serialize};

use super::config::{MAX_POINTS, MIN_POINTS, PATTERN_COUNT, STUTTER_ID};
use crate::error::PluginError;
use crate::state::{ProcessorId, StateBlob};

/// One breakpoint: `x` is the cycle phase and `y` the value, both 0 to 1.
pub type CurvePoint = [f32; 2];

/// Format written into the blob.
const FORMAT_VERSION: u32 = 1;

/// The two curves of one pattern. The volume curve is the gain across the
/// cycle. The time curve is where in the cycle playback reads: the rising
/// diagonal plays straight through, a flatter line slows down, a falling
/// one plays backwards and a step back repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StutterPattern {
    /// Gain, 0 to 1, across the cycle.
    pub volume: Vec<CurvePoint>,
    /// Read position, 0 to 1, across the cycle.
    pub time: Vec<CurvePoint>,
}

impl StutterPattern {
    /// Full volume, playing straight through.
    pub fn unity() -> Self {
        Self {
            volume: full(),
            time: diagonal(),
        }
    }
}

/// Every pattern of one instance.
#[derive(Debug, Clone, PartialEq)]
pub struct StutterPatterns {
    patterns: Vec<StutterPattern>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    patterns: Vec<StutterPattern>,
}

impl Default for StutterPatterns {
    fn default() -> Self {
        Self::factory()
    }
}

impl StutterPatterns {
    /// The factory bank: the named patterns first, the rest unity.
    pub fn factory() -> Self {
        let mut patterns: Vec<StutterPattern> = FACTORY.iter().map(|(_, build)| build()).collect();
        patterns.resize_with(PATTERN_COUNT, StutterPattern::unity);
        Self { patterns }
    }

    /// Reads a saved bank. An empty blob is the factory bank; missing
    /// patterns come from it too, and bad points are cleaned up.
    pub fn from_blob(blob: &StateBlob) -> Result<Self, PluginError> {
        if blob.0.is_empty() {
            return Ok(Self::factory());
        }
        let saved: Saved =
            serde_json::from_slice(&blob.0).map_err(|error| PluginError::InvalidState {
                id: ProcessorId::new(STUTTER_ID),
                reason: format!("expected stutter patterns: {error}"),
            })?;
        let mut bank = Self::factory();
        for (slot, pattern) in bank.patterns.iter_mut().zip(saved.patterns) {
            *slot = StutterPattern {
                volume: clean(pattern.volume, full),
                time: clean(pattern.time, diagonal),
            };
        }
        Ok(bank)
    }

    /// The blob that saves this bank; the factory bank saves as empty.
    pub fn to_blob(&self) -> StateBlob {
        if *self == Self::factory() {
            return StateBlob::default();
        }
        let saved = Saved {
            version: FORMAT_VERSION,
            patterns: self.patterns.clone(),
        };
        // Vectors of finite numbers always serialize.
        StateBlob(serde_json::to_vec(&saved).unwrap_or_default())
    }

    /// Pattern `index`, counted from 0.
    pub fn get(&self, index: usize) -> Option<&StutterPattern> {
        self.patterns.get(index)
    }

    /// Every pattern, in slot order.
    pub fn patterns(&self) -> &[StutterPattern] {
        &self.patterns
    }

    /// Replaces the curves given for pattern `index`, cleaned up as on load.
    /// Returns false for an index past the bank.
    pub fn set(
        &mut self,
        index: usize,
        volume: Option<Vec<CurvePoint>>,
        time: Option<Vec<CurvePoint>>,
    ) -> bool {
        let Some(pattern) = self.patterns.get_mut(index) else {
            return false;
        };
        if let Some(volume) = volume {
            pattern.volume = clean(volume, full);
        }
        if let Some(time) = time {
            pattern.time = clean(time, diagonal);
        }
        true
    }
}

/// Why `points` cannot be a curve, or `None` when it can: 2 to 64 points,
/// `x` and `y` 0 to 1, `x` never falling (equal `x` makes a step).
pub fn curve_problem(points: &[CurvePoint]) -> Option<String> {
    if !(MIN_POINTS..=MAX_POINTS).contains(&points.len()) {
        return Some(format!(
            "a curve needs {MIN_POINTS} to {MAX_POINTS} points, got {}",
            points.len()
        ));
    }
    if let Some([x, y]) = points
        .iter()
        .find(|[x, y]| !(0.0..=1.0).contains(x) || !(0.0..=1.0).contains(y))
    {
        return Some(format!("point [{x}, {y}] is outside 0 to 1"));
    }
    points
        .windows(2)
        .find(|pair| pair[1][0] < pair[0][0])
        .map(|pair| format!("x falls from {} to {}", pair[0][0], pair[1][0]))
}

/// `points` with non-finite points dropped, values clamped, `x` sorted
/// (stable, so steps keep their order) and the count capped; too few points
/// give `fallback`.
fn clean(points: Vec<CurvePoint>, fallback: fn() -> Vec<CurvePoint>) -> Vec<CurvePoint> {
    let mut points: Vec<CurvePoint> = points
        .into_iter()
        .filter(|[x, y]| x.is_finite() && y.is_finite())
        .map(|[x, y]| [x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)])
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    points.truncate(MAX_POINTS);
    if points.len() < MIN_POINTS {
        return fallback();
    }
    points
}

fn full() -> Vec<CurvePoint> {
    vec![[0.0, 1.0], [1.0, 1.0]]
}

fn diagonal() -> Vec<CurvePoint> {
    vec![[0.0, 0.0], [1.0, 1.0]]
}

/// A time curve that repeats the slice starting at `from`, `count` times,
/// each `width` long, from phase `start`.
fn repeats(points: &mut Vec<CurvePoint>, start: f32, from: f32, width: f32, count: usize) {
    for index in 0..count {
        let x = start + index as f32 * width;
        points.push([x, from]);
        points.push([x + width, from + width]);
    }
}

fn half_time() -> StutterPattern {
    StutterPattern {
        volume: full(),
        time: vec![[0.0, 0.0], [1.0, 0.5]],
    }
}

/// The first eighth-note triplet repeated through the first half bar, then
/// straight playback.
fn triplet_stutter() -> StutterPattern {
    let width = 1.0 / 12.0;
    let mut time = Vec::new();
    repeats(&mut time, 0.0, 0.0, width, 6);
    time.extend([[0.5, 0.5], [1.0, 1.0]]);
    StutterPattern {
        volume: full(),
        time,
    }
}

/// Playback slowing from full speed to a stop across the cycle, with a
/// short fade at the very end.
fn tape_stop() -> StutterPattern {
    const STEPS: usize = 16;
    let time = (0..=STEPS)
        .map(|step| {
            let x = step as f32 / STEPS as f32;
            // Speed falls linearly from 1 to 0, so position is x - x²/2.
            [x, x - x * x / 2.0]
        })
        .collect();
    StutterPattern {
        volume: vec![[0.0, 1.0], [0.9, 1.0], [1.0, 0.0]],
        time,
    }
}

/// The first half straight, then the same half played backwards.
fn reverse_tail() -> StutterPattern {
    StutterPattern {
        volume: vec![[0.0, 1.0], [0.5, 1.0], [1.0, 0.7]],
        time: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.0]],
    }
}

/// Sixteenth notes switched on and off.
fn gate_sixteenths() -> StutterPattern {
    const STEPS: usize = 16;
    let mut volume = Vec::new();
    for step in 0..STEPS {
        let level = if step % 2 == 0 { 1.0 } else { 0.0 };
        let x = step as f32 / STEPS as f32;
        volume.push([x, level]);
        volume.push([x + 1.0 / STEPS as f32, level]);
    }
    StutterPattern {
        volume,
        time: diagonal(),
    }
}

/// The first beat played four times.
fn quarter_repeat() -> StutterPattern {
    let mut time = Vec::new();
    repeats(&mut time, 0.0, 0.0, 0.25, 4);
    StutterPattern {
        volume: full(),
        time,
    }
}

/// Straight for half a bar, then sixteenth repeats, then thirty-second
/// repeats, rising in level.
fn build_roll() -> StutterPattern {
    let mut time = vec![[0.0, 0.0], [0.5, 0.5]];
    repeats(&mut time, 0.5, 0.5, 1.0 / 16.0, 4);
    repeats(&mut time, 0.75, 0.75, 1.0 / 32.0, 8);
    StutterPattern {
        volume: vec![[0.0, 0.8], [0.5, 0.8], [1.0, 1.0]],
        time,
    }
}

/// A dip on every beat that swells back, like a sidechain pump.
fn beat_pump() -> StutterPattern {
    const BEATS: usize = 4;
    let mut volume = Vec::new();
    for beat in 0..BEATS {
        let x = beat as f32 / BEATS as f32;
        let width = 1.0 / BEATS as f32;
        volume.push([x, 0.15]);
        volume.push([x + width * 0.6, 1.0]);
        volume.push([x + width, 1.0]);
    }
    StutterPattern {
        volume,
        time: diagonal(),
    }
}

/// Builds one factory pattern.
type Build = fn() -> StutterPattern;

/// The factory patterns, in slot order, with their names.
pub(super) const FACTORY: [(&str, Build); 8] = [
    ("Half-time", half_time),
    ("Triplet stutter", triplet_stutter),
    ("Tape stop", tape_stop),
    ("Reverse tail", reverse_tail),
    ("Gate 1-16", gate_sixteenths),
    ("Quarter repeat", quarter_repeat),
    ("Build roll", build_roll),
    ("Beat pump", beat_pump),
];
