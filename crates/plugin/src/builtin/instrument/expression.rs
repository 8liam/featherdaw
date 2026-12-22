//! Per-note expression of one voice, for instruments that follow MPE.

use crate::{ExpressionKind, NoteExpressionEvent};

/// Semitones the filter moves for a full timbre turn either way.
const TIMBRE_SEMITONES: f64 = 24.0;
/// Extra gain of full pressure.
const PRESSURE_GAIN: f64 = 0.6;
/// Share of the way to a new pressure covered each frame, so steps do not
/// click (about 4 ms at 48 kHz).
const PRESSURE_SMOOTHING: f64 = 0.005;
/// Pressure this close to its target has arrived.
const PRESSURE_SETTLED: f64 = 1e-4;

/// Bend, pressure and timbre of one voice. The default changes nothing, so
/// a voice without expression renders exactly as before.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct VoiceExpression {
    bend: f64,
    /// -1.0 to 1.0 around neutral.
    timbre: f64,
    pressure: f64,
    pressure_target: f64,
}

impl VoiceExpression {
    pub(in crate::builtin) fn apply(&mut self, event: &NoteExpressionEvent) {
        if !event.value.is_finite() {
            return;
        }
        let value = f64::from(event.value);
        match event.kind {
            ExpressionKind::Bend => self.bend = value,
            ExpressionKind::Pressure => self.pressure_target = value.clamp(0.0, 1.0),
            ExpressionKind::Timbre => self.timbre = value.clamp(0.0, 1.0) * 2.0 - 1.0,
        }
    }

    /// Semitones added to the voice's pitch.
    pub(in crate::builtin) fn bend(&self) -> f64 {
        self.bend
    }

    /// Semitones added to the voice's filter cutoff.
    pub(in crate::builtin) fn brightness(&self) -> f64 {
        self.timbre * TIMBRE_SEMITONES
    }

    /// Gain of the next frame.
    pub(in crate::builtin) fn next_gain(&mut self) -> f64 {
        let left = self.pressure_target - self.pressure;
        if left.abs() < PRESSURE_SETTLED {
            self.pressure = self.pressure_target;
        } else {
            self.pressure += left * PRESSURE_SMOOTHING;
        }
        1.0 + self.pressure * PRESSURE_GAIN
    }
}
