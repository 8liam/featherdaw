//! Audio in memory, read from a render or a file.

use std::path::Path;

use studio_analysis::features::{integrated_loudness_channels, peak_dbfs, rms_dbfs};
use studio_analysis::scan::{MixScan, scan};
use studio_core::SampleBuffer;
use studio_engine::RenderedAudio;

use super::config::LISTEN_RATE;
use crate::error::ToolError;

/// Two channels of one length.
#[derive(Debug, Clone, Default)]
pub(super) struct Heard {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: u32,
}

impl From<RenderedAudio> for Heard {
    fn from(audio: RenderedAudio) -> Self {
        let count = usize::from(audio.channels.max(1));
        let channel = |index: usize| {
            audio
                .samples
                .iter()
                .skip(index.min(count - 1))
                .step_by(count)
                .copied()
                .collect()
        };
        Self {
            left: channel(0),
            right: channel(1),
            sample_rate: audio.sample_rate,
        }
    }
}

impl From<SampleBuffer> for Heard {
    fn from(buffer: SampleBuffer) -> Self {
        let channel = |index: usize| {
            let start = index * buffer.frames;
            buffer
                .data
                .get(start..start + buffer.frames)
                .unwrap_or(&[])
                .to_vec()
        };
        Self {
            left: channel(0),
            right: channel(usize::from(buffer.channels > 1)),
            sample_rate: buffer.sample_rate,
        }
    }
}

impl Heard {
    /// Decodes a file at the rate the tools listen at.
    pub fn open(path: &Path) -> Result<Self, ToolError> {
        studio_media::decode_file(path, LISTEN_RATE)
            .map(Self::from)
            .map_err(|error| ToolError::Arguments(format!("{}: {error}", path.display())))
    }

    /// Length in seconds.
    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / f64::from(self.sample_rate.max(1))
    }

    /// The part between two times, cut to the audio.
    pub fn part(&self, start_secs: f64, end_secs: f64) -> Self {
        let at = |secs: f64| {
            ((secs * f64::from(self.sample_rate)).max(0.0) as usize).min(self.left.len())
        };
        let start = at(start_secs);
        let range = start..at(end_secs).max(start);
        Self {
            left: self.left[range.clone()].to_vec(),
            right: self.right[range].to_vec(),
            sample_rate: self.sample_rate,
        }
    }

    pub fn mono(&self) -> Vec<f32> {
        self.left
            .iter()
            .zip(&self.right)
            .map(|(left, right)| (left + right) / 2.0)
            .collect()
    }

    pub fn lufs(&self) -> Option<f32> {
        integrated_loudness_channels(&[&self.left, &self.right], self.sample_rate)
    }

    pub fn peak_db(&self) -> f32 {
        peak_dbfs(&self.left).max(peak_dbfs(&self.right))
    }

    /// Peak over RMS, in dB.
    pub fn crest_db(&self) -> f32 {
        let both: Vec<f32> = self.left.iter().chain(&self.right).copied().collect();
        self.peak_db() - rms_dbfs(&both)
    }

    pub fn scan(&self) -> Result<MixScan, ToolError> {
        Ok(scan(&self.left, &self.right, self.sample_rate)?)
    }
}

/// `value` with one decimal, as the tools report levels.
pub(super) fn round1(value: f32) -> f64 {
    (f64::from(value) * 10.0).round() / 10.0
}

/// `value` with two decimals, as the tools report shares.
pub(super) fn round2(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}
