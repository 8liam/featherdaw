//! Public engine types.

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
}

/// Export settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportOptions {
    /// Output sample format.
    pub bit_depth: BitDepth,
}

/// What an export wrote.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportReport {
    /// Frames written.
    pub frames: u64,
    /// Highest absolute sample value.
    pub peak: f32,
}
