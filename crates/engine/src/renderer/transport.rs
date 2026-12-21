//! Musical position and the mapping between ticks and frames.

use studio_core::time::frames_per_tick;
use studio_core::{Bpm, PlayMode, Tick};

use crate::config::FRAME_EPSILON;

/// Where playback is. Positions are an anchor tick plus a whole number of
/// frames, so they do not depend on how audio is split into blocks.
#[derive(Debug, Clone)]
pub(crate) struct Transport {
    pub(crate) playing: bool,
    pub(crate) mode: PlayMode,
    /// Pattern index looped in pattern mode.
    pub(crate) pattern: u32,
    pub(crate) recording: bool,
    pub(crate) wrapped_ticks: u64,
    sample_rate: u32,
    tempo: Bpm,
    frames_per_tick: f64,
    anchor_tick: f64,
    /// Frames rendered since the anchor.
    frame: u64,
}

impl Transport {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let tempo = Bpm::default();
        Self {
            playing: false,
            mode: PlayMode::default(),
            pattern: 0,
            recording: false,
            wrapped_ticks: 0,
            sample_rate,
            tempo,
            frames_per_tick: frames_per_tick(sample_rate, tempo),
            anchor_tick: 0.0,
            frame: 0,
        }
    }

    /// Current position in ticks.
    pub(crate) fn position(&self) -> f64 {
        self.anchor_tick + self.frame as f64 / self.frames_per_tick
    }

    /// The position as a whole tick.
    pub(crate) fn tick(&self) -> Tick {
        Tick((self.position() + FRAME_EPSILON).max(0.0) as u64)
    }

    pub(crate) fn seek(&mut self, tick: f64) {
        self.wrapped_ticks = 0;
        self.anchor_tick = tick.max(0.0);
        self.frame = 0;
    }

    /// Moves the playhead back by one loop without losing the fraction of a frame.
    pub(crate) fn wrap(&mut self, length: Tick) {
        self.anchor_tick -= length.0 as f64;
        self.wrapped_ticks = self.wrapped_ticks.saturating_add(length.0);
    }

    /// Changes tempo at the current position. Returns new frames per old frame.
    pub(crate) fn set_tempo(&mut self, tempo: Bpm) -> Option<f64> {
        let tempo = tempo.clamped();
        if tempo == self.tempo {
            return None;
        }
        let old = self.frames_per_tick;
        self.anchor_tick = self.position();
        self.frame = 0;
        self.tempo = tempo;
        self.frames_per_tick = frames_per_tick(self.sample_rate, tempo);
        Some(self.frames_per_tick / old)
    }

    /// Frames from now until `tick`. Zero or less means it is due.
    pub(crate) fn frames_until(&self, tick: u64) -> i64 {
        self.frames_until_exact(tick as f64)
    }

    /// Frames until the first frame at or after a fractional tick.
    pub(crate) fn frames_until_exact(&self, tick: f64) -> i64 {
        let exact = (tick - self.anchor_tick) * self.frames_per_tick;
        (exact - FRAME_EPSILON).ceil() as i64 - self.frame as i64
    }

    /// Whether `tick` lies before the frame about to be rendered.
    pub(crate) fn passed(&self, tick: u64) -> bool {
        self.frames_until(tick) < 0
    }

    pub(crate) fn due(&self, tick: u64) -> bool {
        self.frames_until(tick) <= 0
    }

    /// Frames between two ticks, at least one.
    pub(crate) fn frames_between(&self, from: u64, to: u64) -> u64 {
        let length = self.frames_until(to) - self.frames_until(from);
        length.max(1) as u64
    }

    pub(crate) fn tempo(&self) -> Bpm {
        self.tempo
    }

    pub(crate) fn frames_per_tick(&self) -> f64 {
        self.frames_per_tick
    }

    pub(crate) fn advance(&mut self, frames: usize) {
        self.frame += frames as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_map_to_exact_frames_at_120_bpm() {
        let mut transport = Transport::new(48_000);
        transport.set_tempo(Bpm(120.0));
        assert_eq!(transport.frames_until(24), 6_000);
        transport.advance(6_000);
        assert!(transport.due(24) && !transport.passed(24));
        assert_eq!(transport.tick(), Tick(24));
    }

    #[test]
    fn tempo_change_keeps_the_position() {
        let mut transport = Transport::new(48_000);
        transport.set_tempo(Bpm(120.0));
        transport.advance(12_000);
        assert_eq!(transport.set_tempo(Bpm(60.0)), Some(2.0));
        assert_eq!(transport.tick(), Tick(48));
    }
}
