//! Tempo and transport an Audio Unit reads through its host callbacks.
//!
//! The processor writes the block's transport before each render and the
//! unit reads it back from inside `AudioUnitRender`, both on the audio
//! thread. Atomics keep the shared state free of locks and of `unsafe`.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use studio_plugin::TransportInfo;
use studio_plugin::config::SECONDS_PER_MINUTE;

use super::config::{DEFAULT_BEATS_PER_BAR, DEFAULT_TEMPO, TIME_SIGNATURE_DENOMINATOR};

/// What the host callbacks answer, as of the block being rendered.
#[derive(Debug)]
pub(crate) struct HostClock {
    tempo: AtomicU64,
    beat: AtomicU64,
    sample_rate: AtomicU64,
    beats_per_bar: AtomicU32,
    playing: AtomicBool,
    changed: AtomicBool,
}

/// One answer to the beat, musical time and transport callbacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ClockReading {
    pub(crate) tempo: f64,
    pub(crate) beat: f64,
    pub(crate) playing: bool,
    pub(crate) beats_per_bar: u32,
    pub(crate) sample_rate: f64,
}

impl ClockReading {
    /// Frames from the start of the block to the next whole beat.
    pub(crate) fn frames_to_next_beat(&self) -> u32 {
        if self.tempo <= 0.0 {
            return 0;
        }
        let fraction = self.beat - self.beat.floor();
        if fraction == 0.0 {
            return 0;
        }
        let frames_per_beat = self.sample_rate * SECONDS_PER_MINUTE / self.tempo;
        ((1.0 - fraction) * frames_per_beat).round() as u32
    }

    /// Beat at which the current bar started.
    pub(crate) fn bar_start_beat(&self) -> f64 {
        let bar = f64::from(self.beats_per_bar.max(1));
        (self.beat / bar).floor() * bar
    }

    /// Position in samples from the song start, at the current tempo.
    pub(crate) fn sample_in_timeline(&self) -> f64 {
        if self.tempo <= 0.0 {
            return 0.0;
        }
        self.beat * SECONDS_PER_MINUTE / self.tempo * self.sample_rate
    }

    /// The time signature as numerator and denominator.
    pub(crate) fn time_signature(&self) -> (f32, u32) {
        (self.beats_per_bar as f32, TIME_SIGNATURE_DENOMINATOR)
    }
}

impl HostClock {
    /// A stopped clock at the default tempo.
    pub(crate) fn new() -> Self {
        Self {
            tempo: AtomicU64::new(DEFAULT_TEMPO.to_bits()),
            beat: AtomicU64::new(0.0_f64.to_bits()),
            sample_rate: AtomicU64::new(0.0_f64.to_bits()),
            beats_per_bar: AtomicU32::new(DEFAULT_BEATS_PER_BAR),
            playing: AtomicBool::new(false),
            changed: AtomicBool::new(false),
        }
    }

    /// Sets the rate positions are counted in.
    pub(crate) fn set_sample_rate(&self, sample_rate: u32) {
        self.sample_rate
            .store(f64::from(sample_rate).to_bits(), Ordering::Relaxed);
    }

    /// Stores the transport of the block about to render.
    pub(crate) fn update(&self, transport: &TransportInfo) {
        let tempo = if transport.tempo > 0.0 {
            transport.tempo
        } else {
            DEFAULT_TEMPO
        };
        self.tempo.store(tempo.to_bits(), Ordering::Relaxed);
        self.beat
            .store(transport.position_beats.to_bits(), Ordering::Relaxed);
        let bar = u32::from(transport.beats_per_bar.max(1));
        self.beats_per_bar.store(bar, Ordering::Relaxed);
        let was = self.playing.swap(transport.playing, Ordering::Relaxed);
        if was != transport.playing {
            self.changed.store(true, Ordering::Relaxed);
        }
    }

    /// The current values.
    pub(crate) fn read(&self) -> ClockReading {
        ClockReading {
            tempo: f64::from_bits(self.tempo.load(Ordering::Relaxed)),
            beat: f64::from_bits(self.beat.load(Ordering::Relaxed)),
            playing: self.playing.load(Ordering::Relaxed),
            beats_per_bar: self.beats_per_bar.load(Ordering::Relaxed),
            sample_rate: f64::from_bits(self.sample_rate.load(Ordering::Relaxed)),
        }
    }

    /// Whether play started or stopped since the last call.
    pub(crate) fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transport(playing: bool, tempo: f64, beat: f64) -> TransportInfo {
        TransportInfo {
            playing,
            tempo,
            position_beats: beat,
            beats_per_bar: 4,
        }
    }

    #[test]
    fn readings_follow_the_transport() {
        let clock = HostClock::new();
        clock.set_sample_rate(48_000);
        clock.update(&transport(true, 120.0, 5.5));
        let reading = clock.read();
        assert_eq!(reading.tempo, 120.0);
        assert!(reading.playing);
        // Half a beat at 120 bpm and 48 kHz is 12 000 frames.
        assert_eq!(reading.frames_to_next_beat(), 12_000);
        assert_eq!(reading.bar_start_beat(), 4.0);
        assert_eq!(reading.sample_in_timeline(), 5.5 * 0.5 * 48_000.0);
        assert_eq!(reading.time_signature(), (4.0, 4));
        assert!(clock.take_changed());
        assert!(!clock.take_changed());
        clock.update(&transport(false, 0.0, 0.0));
        assert!(clock.take_changed());
        assert_eq!(clock.read().tempo, DEFAULT_TEMPO);
        assert_eq!(clock.read().frames_to_next_beat(), 0);
    }
}
