//! Public engine types.

use studio_core::Tick;

use crate::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// How to open the output stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Requested sample rate.
    pub preferred_sample_rate: u32,
    /// Requested buffer size.
    pub buffer_frames: u32,
    /// Output device. `None` is the system default.
    pub device_name: Option<String>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            preferred_sample_rate: DEFAULT_SAMPLE_RATE,
            buffer_frames: DEFAULT_BUFFER_FRAMES,
            device_name: None,
        }
    }
}

/// An output device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Device name.
    pub name: String,
    /// Whether it is the system default.
    pub is_default: bool,
}

/// Sample format of an exported file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BitDepth {
    /// 16-bit integer.
    #[default]
    Sixteen,
    /// 24-bit integer.
    TwentyFour,
    /// 32-bit float, unclamped.
    Float32,
}

/// What happens to the sound that rings on past the end of the render.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TailMode {
    /// Keep a fixed tail after the end (FL's "leave remainder").
    #[default]
    Leave,
    /// Stop exactly at the end (FL's "cut remainder").
    Cut,
    /// Mix the tail back onto the start, so the file loops cleanly (FL's
    /// "wrap remainder"). The file is as long as the song.
    Wrap,
}

/// A stretch of song time to render. `end` is after `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderRange {
    /// First tick rendered.
    pub start: Tick,
    /// First tick after the render.
    pub end: Tick,
}

/// Export settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportOptions {
    /// Output sample format.
    pub bit_depth: BitDepth,
    /// What happens to the sound past the end.
    pub tail: TailMode,
    /// Song time to render; `None` renders the whole song.
    pub range: Option<RenderRange>,
}

/// A render held in memory, interleaved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderedAudio {
    /// Interleaved samples, `channels` per frame.
    pub samples: Vec<f32>,
    /// Channels per frame.
    pub channels: u16,
    /// Frames per second.
    pub sample_rate: u32,
    /// Highest absolute sample value.
    pub peak: f32,
}

impl RenderedAudio {
    /// Frames held.
    pub fn frames(&self) -> u64 {
        (self.samples.len() / usize::from(self.channels.max(1))) as u64
    }
}

/// What an export wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportReport {
    /// Frames written.
    pub frames: u64,
    /// Highest absolute sample value.
    pub peak: f32,
}
