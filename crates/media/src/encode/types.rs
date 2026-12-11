//! Encoder settings.

/// Bits per sample of a FLAC file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FlacBits {
    /// 16-bit.
    Sixteen,
    /// 24-bit.
    #[default]
    TwentyFour,
}

impl FlacBits {
    /// Bits per sample.
    pub fn bits(self) -> u32 {
        match self {
            Self::Sixteen => 16,
            Self::TwentyFour => 24,
        }
    }
}

/// A compressed file format and its settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EncodeFormat {
    /// Lossless FLAC.
    Flac {
        /// Bits per sample.
        bits: FlacBits,
    },
    /// MPEG-1 Layer III, constant bitrate.
    Mp3 {
        /// Bitrate in kbps, snapped to the nearest legal value.
        kbps: u32,
    },
    /// Ogg Vorbis, variable bitrate.
    Ogg {
        /// Quality from -1 to 10, as oggenc's `-q`.
        quality: f32,
    },
}
