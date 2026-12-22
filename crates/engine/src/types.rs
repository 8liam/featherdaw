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
    /// Open at the rate the device runs at now, whatever
    /// `preferred_sample_rate` says. For reopening after the device changed
    /// its rate, so the engine does not fight whoever changed it.
    pub follow_device_rate: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            preferred_sample_rate: DEFAULT_SAMPLE_RATE,
            buffer_frames: DEFAULT_BUFFER_FRAMES,
            device_name: None,
            follow_device_rate: false,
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

/// Gain applied to the whole render once it is measured.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum LevelMode {
    /// Leave the level as rendered.
    #[default]
    Off,
    /// Scale so the highest sample sits at `ceiling_db` dBFS (FL's
    /// "normalize").
    Normalize {
        /// Target sample peak in dBFS.
        ceiling_db: f32,
    },
    /// Scale toward an integrated loudness, never past a true-peak ceiling.
    /// Gain only: no limiter, so a loud target under a low ceiling stops
    /// short and the report says where it landed.
    Loudness {
        /// Target integrated loudness in LUFS.
        lufs: f32,
        /// Highest true peak allowed, in dBTP.
        true_peak_db: f32,
    },
    /// A fixed gain, such as the one the master file of a stem render got,
    /// so the stems still sum to it.
    Gain {
        /// Gain in dB.
        db: f32,
    },
}

/// Export settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportOptions {
    /// Output sample format.
    pub bit_depth: BitDepth,
    /// What happens to the sound past the end.
    pub tail: TailMode,
    /// Song time to render; `None` renders the whole song.
    pub range: Option<RenderRange>,
    /// Add TPDF dither when the float render is reduced to 16 or 24 bits.
    /// Float output is never dithered.
    pub dither: bool,
    /// Gain applied once the whole render is measured.
    pub level: LevelMode,
}

/// BS.1770 loudness of a render.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LoudnessReading {
    /// Gated integrated loudness in LUFS; `None` when everything is below
    /// the -70 LUFS gate.
    pub integrated_lufs: Option<f32>,
    /// Peak of the 4x oversampled signal in dBTP; `None` for silence.
    pub true_peak_dbtp: Option<f32>,
}

impl LoudnessReading {
    /// The reading after a gain of `gain_db`.
    pub fn with_gain(self, gain_db: f32) -> Self {
        Self {
            integrated_lufs: self.integrated_lufs.map(|lufs| lufs + gain_db),
            true_peak_dbtp: self.true_peak_dbtp.map(|peak| peak + gain_db),
        }
    }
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
    /// Loudness of `samples`.
    pub loudness: LoudnessReading,
    /// Gain `ExportOptions::level` applied, in dB.
    pub gain_db: f32,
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
    /// Loudness of the audio written, before dither and encoding.
    pub loudness: LoudnessReading,
    /// Gain `ExportOptions::level` applied, in dB.
    pub gain_db: f32,
}

impl From<&RenderedAudio> for ExportReport {
    fn from(audio: &RenderedAudio) -> Self {
        Self {
            frames: audio.frames(),
            peak: audio.peak,
            loudness: audio.loudness,
            gain_db: audio.gain_db,
        }
    }
}
