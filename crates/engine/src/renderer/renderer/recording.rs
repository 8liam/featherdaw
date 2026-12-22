//! Starts the recording clock at the first transport frame after count-in.

use std::time::{Duration, Instant};

use studio_core::Tick;

use super::Renderer;
use crate::renderer::scheduler::{beat_ticks, playhead};

pub(super) struct Recording {
    pub(super) origin: Tick,
    pub(super) unwrapped_start: u64,
    pub(super) started_at: Option<Instant>,
    /// Song playback keeps looping over the time selection.
    pub(super) loops: bool,
    beats_left: u16,
    beat_frames: usize,
    frames_left: usize,
}

impl Renderer {
    pub(super) fn start_recording(&mut self, count_in_bars: u8, loops: bool) {
        if self.recording.is_some() {
            return;
        }
        let count_in = if self.transport.playing {
            0
        } else {
            u16::from(count_in_bars)
        };
        self.transport.recording = true;
        self.recording = Some(Recording {
            origin: playhead(&self.transport, &self.song),
            unwrapped_start: self.transport.tick().0 + self.transport.wrapped_ticks,
            started_at: None,
            loops,
            beats_left: count_in * u16::from(self.beats_per_bar()),
            beat_frames: (self.transport.frames_per_tick() * beat_ticks(&self.song) as f64).round()
                as usize,
            frames_left: 0,
        });
    }

    fn beats_per_bar(&self) -> u8 {
        self.song.time_signature.numerator.max(1)
    }

    pub(super) fn end_recording(&mut self) {
        if self
            .recording
            .take()
            .is_some_and(|take| take.started_at.is_none())
        {
            self.metronome.silence();
        }
        self.transport.recording = false;
    }

    /// Returns the number of frames to render before the next count-in beat.
    pub(super) fn advance_count_in(&mut self, length: usize, time: Instant) -> usize {
        let beats_per_bar = self.beats_per_bar();
        // The first transport frame is heard this much later.
        self.mixer.refresh(&self.processors);
        let latency =
            Duration::from_secs_f64(self.mixer.latency() as f64 / f64::from(self.sample_rate));
        let Some(recording) = self.recording.as_mut() else {
            return length;
        };
        if recording.started_at.is_some() {
            return length;
        }
        if recording.frames_left == 0 {
            if recording.beats_left == 0 {
                recording.started_at = Some(time + latency);
                if !self.transport.playing {
                    self.transport.playing = true;
                    self.reschedule();
                }
                return length;
            }
            self.metronome
                .trigger_count_in(recording.beats_left % u16::from(beats_per_bar) == 0);
            recording.beats_left -= 1;
            recording.frames_left = recording.beat_frames.max(1);
        }
        let frames = length.min(recording.frames_left);
        recording.frames_left -= frames;
        frames
    }
}
