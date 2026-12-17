//! The step gate: a tempo-synced row of up to 32 steps, each on or off with
//! its own level, that multiplies Shift's volume envelope. Every step is a
//! plain parameter, so patterns save with the project and can be set over
//! MCP with `set_processor_param`.

use super::config::*;
use crate::builtin::effect::{is_on, percent_param, stepped_param, toggle_param};
use crate::param::ParamDescriptor;

/// The id of a gate step's field.
pub(super) const fn step_id(index: usize, field: u32) -> u32 {
    GATE_STEP_BASE + index as u32 * IDS_PER_STEP + field
}

/// Default pattern: every other step open, a straight chop at the rate.
const fn default_on(index: usize) -> bool {
    index.is_multiple_of(2)
}

/// Descriptors of the gate parameters.
pub(super) fn params() -> Vec<ParamDescriptor> {
    let rates: Vec<&'static str> = GATE_RATES.iter().map(|(label, _)| *label).collect();
    let mut params = vec![
        toggle_param(GATE, GATE_NAME, GATE_DEFAULT),
        stepped_param(
            GATE_STEPS,
            GATE_STEPS_NAME,
            GATE_STEPS_RANGE,
            GATE_STEPS_DEFAULT,
        ),
        ParamDescriptor::choice(GATE_RATE, GATE_RATE_NAME, &rates, GATE_RATE_DEFAULT),
        percent_param(
            GATE_DEPTH,
            GATE_DEPTH_NAME,
            GATE_DEPTH_RANGE,
            GATE_DEPTH_DEFAULT,
        ),
        percent_param(
            GATE_SWING,
            GATE_SWING_NAME,
            GATE_SWING_RANGE,
            GATE_SWING_DEFAULT,
        ),
    ];
    for index in 0..GATE_MAX_STEPS {
        let mut on = toggle_param(step_id(index, STEP_ON), "", default_on(index));
        on.name = format!("{STEP_PREFIX} {} {STEP_ON_SUFFIX}", index + 1).into();
        let mut level = percent_param(
            step_id(index, STEP_LEVEL),
            "",
            GATE_DEPTH_RANGE,
            STEP_LEVEL_DEFAULT,
        );
        level.name = format!("{STEP_PREFIX} {} {STEP_LEVEL_SUFFIX}", index + 1).into();
        params.extend([on, level]);
    }
    params
}

/// Gate settings and pattern.
pub(super) struct Gate {
    pub(super) on: bool,
    steps: usize,
    rate: usize,
    depth: f32,
    swing: f64,
    open: [bool; GATE_MAX_STEPS],
    level: [f32; GATE_MAX_STEPS],
}

impl Default for Gate {
    fn default() -> Self {
        Self {
            on: GATE_DEFAULT,
            steps: GATE_STEPS_DEFAULT as usize,
            rate: GATE_RATE_DEFAULT,
            depth: GATE_DEPTH_DEFAULT as f32,
            swing: GATE_SWING_DEFAULT,
            open: std::array::from_fn(default_on),
            level: [STEP_LEVEL_DEFAULT as f32; GATE_MAX_STEPS],
        }
    }
}

impl Gate {
    /// Sets a gate parameter; returns false for an id that is not one.
    pub(super) fn set(&mut self, id: u32, value: f64) -> bool {
        let unit = |range: (f64, f64)| value.clamp(range.0, range.1);
        match id {
            GATE => self.on = is_on(value),
            GATE_STEPS => {
                self.steps = (value.round() as usize).clamp(1, GATE_MAX_STEPS);
            }
            GATE_RATE => {
                self.rate = (value.max(0.0).round() as usize).min(GATE_RATES.len() - 1);
            }
            GATE_DEPTH => self.depth = unit(GATE_DEPTH_RANGE) as f32,
            GATE_SWING => self.swing = unit(GATE_SWING_RANGE),
            _ => {
                let span = GATE_MAX_STEPS as u32 * IDS_PER_STEP;
                if !(GATE_STEP_BASE..GATE_STEP_BASE + span).contains(&id) {
                    return false;
                }
                let offset = id - GATE_STEP_BASE;
                let index = (offset / IDS_PER_STEP) as usize;
                match offset % IDS_PER_STEP {
                    STEP_ON => self.open[index] = is_on(value),
                    _ => self.level[index] = unit(GATE_DEPTH_RANGE) as f32,
                }
            }
        }
        true
    }

    /// Beats in one step.
    pub(super) fn step_beats(&self) -> f64 {
        GATE_RATES[self.rate].1
    }

    /// Steps in one pattern.
    pub(super) fn steps(&self) -> usize {
        self.steps
    }

    /// The pattern step that plays at song position `beat`. Swing moves the
    /// start of every second step later by up to half a step.
    pub(super) fn step_at(&self, beat: f64) -> usize {
        let position = beat / self.step_beats();
        let pair = position.div_euclid(2.0);
        let split = 1.0 + self.swing * GATE_SWING_SPAN;
        let second = position.rem_euclid(2.0) >= split;
        let index = pair as i64 * 2 + i64::from(second);
        index.rem_euclid(self.steps as i64) as usize
    }

    /// Gain of the gate at `beat`: 1 on an open step at full level, down to
    /// `1 - depth` on a closed one.
    pub(super) fn gain(&self, beat: f64) -> f32 {
        let step = self.step_at(beat);
        let level = if self.open[step] {
            self.level[step]
        } else {
            0.0
        };
        1.0 - self.depth * (1.0 - level)
    }
}
