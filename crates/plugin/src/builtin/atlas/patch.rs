//! A loaded patch: decoded samples and the regions that map keys and
//! velocities onto them. Built off the audio thread and shared by `Arc`.

use std::sync::Arc;

use super::config::{CENTS, MAX_KEY};

/// Decoded audio of one sample, mono or stereo.
#[derive(Debug)]
pub(super) enum SampleData {
    Mono { rate: f64, frames: Vec<f32> },
    Stereo { rate: f64, frames: Vec<[f32; 2]> },
}

impl SampleData {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Mono { frames, .. } => frames.len(),
            Self::Stereo { frames, .. } => frames.len(),
        }
    }

    pub(super) fn rate(&self) -> f64 {
        match self {
            Self::Mono { rate, .. } | Self::Stereo { rate, .. } => *rate,
        }
    }

    /// Frame `index`, which must be below `len`.
    pub(super) fn frame(&self, index: usize) -> [f64; 2] {
        match self {
            Self::Mono { frames, .. } => {
                let value = f64::from(frames[index]);
                [value, value]
            }
            Self::Stereo { frames, .. } => {
                let [left, right] = frames[index];
                [f64::from(left), f64::from(right)]
            }
        }
    }
}

/// How a region loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum LoopMode {
    /// Plays to the end; note-off releases.
    #[default]
    NoLoop,
    /// Plays to the end and ignores note-off.
    OneShot,
    /// Loops until the voice ends.
    Continuous,
    /// Loops while the key is held, then plays out.
    Sustain,
}

/// Amplitude envelope of a region, in seconds, sustain as 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EnvSpec {
    pub delay: f64,
    pub attack: f64,
    pub hold: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Default for EnvSpec {
    fn default() -> Self {
        Self {
            delay: 0.0,
            attack: 0.0,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.0,
        }
    }
}

/// One key and velocity zone mapped onto a sample.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Region {
    /// Index into `Patch::samples`.
    pub sample: usize,
    pub lokey: u8,
    pub hikey: u8,
    pub lovel: u8,
    pub hivel: u8,
    /// Key that plays the sample at its recorded pitch.
    pub keycenter: u8,
    /// Pitch offset in cents (SFZ `tune` plus `transpose * 100`).
    pub tune: f64,
    /// Cents per key away from `keycenter`.
    pub keytrack: f64,
    /// Linear gain.
    pub gain: f64,
    /// -1 (left) to 1 (right).
    pub pan: f64,
    pub loop_mode: LoopMode,
    /// First frame of the loop.
    pub loop_start: usize,
    /// One past the last frame of the loop.
    pub loop_end: usize,
    /// First frame played.
    pub offset: usize,
    /// One past the last frame played.
    pub end: usize,
    pub env: EnvSpec,
    /// Round robin: the region plays on note `seq_position` of every
    /// `seq_length` notes of its key, both from 1.
    pub seq_length: u32,
    pub seq_position: u32,
    /// Choke group the region belongs to, 0 for none.
    pub group: u32,
    /// Starting a region of this group releases this one, 0 for none.
    pub off_by: u32,
}

impl Default for Region {
    fn default() -> Self {
        Self {
            sample: 0,
            lokey: 0,
            hikey: MAX_KEY,
            lovel: 1,
            hivel: MAX_KEY,
            keycenter: 60,
            tune: 0.0,
            keytrack: CENTS,
            gain: 1.0,
            pan: 0.0,
            loop_mode: LoopMode::NoLoop,
            loop_start: 0,
            loop_end: 0,
            offset: 0,
            end: usize::MAX,
            env: EnvSpec::default(),
            seq_length: 1,
            seq_position: 1,
            group: 0,
            off_by: 0,
        }
    }
}

impl Region {
    pub(super) fn matches(&self, key: u8, velocity: u8) -> bool {
        (self.lokey..=self.hikey).contains(&key) && (self.lovel..=self.hivel).contains(&velocity)
    }

    /// Clamps frame positions to `length` so playback never reads past the
    /// sample, and drops a loop that is empty.
    pub(super) fn fit(&mut self, length: usize) {
        self.end = self.end.min(length);
        self.offset = self.offset.min(self.end.saturating_sub(1));
        self.loop_end = self.loop_end.min(self.end);
        if self.loop_start >= self.loop_end {
            self.loop_start = 0;
            self.loop_end = 0;
            if matches!(self.loop_mode, LoopMode::Continuous | LoopMode::Sustain) {
                self.loop_mode = LoopMode::NoLoop;
            }
        }
    }
}

/// A playable patch.
#[derive(Debug)]
pub(super) struct Patch {
    pub samples: Vec<Arc<SampleData>>,
    pub regions: Vec<Region>,
}
