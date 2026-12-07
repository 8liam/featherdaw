//! Public media types.

/// Facts about an audio file read without decoding it all.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFileInfo {
    /// Container or codec name.
    pub format: String,
    /// Channel count.
    pub channels: u16,
    /// Frames per second in the file.
    pub sample_rate: u32,
    /// Length in seconds.
    pub duration_secs: f64,
}
