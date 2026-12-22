//! The song position an effect with a tempo-synced cycle follows.

use crate::processor::TransportInfo;

/// Counts beats through a block, from the host's position or on its own.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct CycleClock {
    /// Position in beats of the frame being rendered.
    pub(in crate::builtin) beat: f64,
    last_position: f64,
    was_playing: bool,
}

impl CycleClock {
    /// Follows the host clock at block starts and free-runs while it is
    /// stopped. A `free` clock restarts when playback starts instead.
    pub(in crate::builtin) fn sync(&mut self, transport: &TransportInfo, free: bool) {
        let position = transport.position_beats;
        if !position.is_finite() {
            return;
        }
        let started = transport.playing && !self.was_playing;
        if free {
            if started {
                self.beat = 0.0;
            }
        } else if transport.playing && (position != self.last_position || started) {
            self.beat = position;
        }
        self.last_position = position;
        self.was_playing = transport.playing;
    }
}

/// The phase of `beat` in a cycle, 0 to 1.
pub(in crate::builtin) fn cycle_phase(beat: f64, cycle_beats: f64) -> f64 {
    (beat / cycle_beats).rem_euclid(1.0)
}

/// `value`, or `fallback` when it is not a usable positive number.
pub(in crate::builtin) fn positive_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Zero for samples that are not finite, so one bad sample cannot poison a
/// history buffer.
pub(in crate::builtin) fn finite(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}
