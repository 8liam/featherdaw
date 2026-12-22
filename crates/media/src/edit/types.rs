//! Audio editor types.

use serde::{Deserialize, Serialize};
use studio_core::{FadeCurve, SampleBuffer, WaveformPeaks};

use super::config::ZERO_SNAP_SECONDS;
use super::noise::NoiseProfile;
use crate::compute_plane_peaks;

/// Decoded audio being edited: one plane per channel, all the same length.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioDoc {
    /// Frames per second.
    pub sample_rate: u32,
    /// One plane per channel.
    pub planes: Vec<Vec<f32>>,
}

/// A half-open range of frames, `start..end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameRange {
    /// First frame.
    pub start: usize,
    /// Frame after the last.
    pub end: usize,
}

/// One edit. Ranges are in frames and must lie inside the audio.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum EditOp {
    /// Copy the range to the clipboard, then delete it.
    Cut {
        /// Frames to cut.
        range: FrameRange,
    },
    /// Copy the range to the clipboard.
    Copy {
        /// Frames to copy.
        range: FrameRange,
    },
    /// Insert the clipboard at a frame.
    Paste {
        /// Frame the clipboard starts at; the audio there moves later.
        at: usize,
    },
    /// Remove the range; later audio moves earlier.
    Delete {
        /// Frames to remove.
        range: FrameRange,
    },
    /// Keep only the range.
    Trim {
        /// Frames to keep.
        range: FrameRange,
    },
    /// Set the range to silence, keeping the length.
    Silence {
        /// Frames to silence.
        range: FrameRange,
    },
    /// Scale the range so its loudest sample reaches a level. Silence stays
    /// silent.
    Normalize {
        /// Frames to scale.
        range: FrameRange,
        /// Peak to reach, in dBFS; defaults to 0.
        #[serde(default)]
        peak_db: Option<f32>,
    },
    /// Scale the range to an integrated loudness (BS.1770). Peaks may pass
    /// full scale; files are saved as 32-bit float, so nothing clips.
    NormalizeLoudness {
        /// Frames to scale.
        range: FrameRange,
        /// Loudness to reach, in LUFS.
        lufs: f32,
    },
    /// Remove each channel's constant offset.
    RemoveDc {
        /// Frames to center.
        range: FrameRange,
    },
    /// Make the range loop without a click, with a constant power crossfade.
    /// The end of the range fades into the audio before its start. A range
    /// at frame 0 has none, so its end is folded onto its start and the
    /// range gets `fade` frames shorter.
    CrossfadeLoop {
        /// The loop.
        range: FrameRange,
        /// Crossfade length in frames.
        fade: usize,
    },
    /// Learn the noise to remove from a range that holds only noise.
    LearnNoise {
        /// Frames with only noise.
        range: FrameRange,
    },
    /// Lower the learned noise by spectral subtraction.
    ReduceNoise {
        /// Frames to clean.
        range: FrameRange,
        /// How much, 0 to 1.
        amount: f32,
    },
    /// Play the range backwards.
    Reverse {
        /// Frames to reverse.
        range: FrameRange,
    },
    /// Ramp the range up: the first frame is silent, the last unchanged.
    FadeIn {
        /// Frames of the fade.
        range: FrameRange,
        /// Shape of the ramp.
        #[serde(default)]
        curve: FadeCurve,
    },
    /// Ramp the range down: the first frame is unchanged, the last silent.
    FadeOut {
        /// Frames of the fade.
        range: FrameRange,
        /// Shape of the ramp.
        #[serde(default)]
        curve: FadeCurve,
    },
    /// Change the level of the range.
    Gain {
        /// Frames to change.
        range: FrameRange,
        /// Change in decibels; negative is quieter.
        db: f32,
    },
    /// Insert silence at a frame.
    InsertSilence {
        /// Frame the silence starts at.
        at: usize,
        /// Frames of silence.
        frames: usize,
    },
    /// Keep one part of the range's sound and drop the rest.
    Isolate {
        /// Frames to change.
        range: FrameRange,
        /// Part to keep.
        part: IsolatePart,
    },
}

/// A part of a sound that can be separated without a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IsolatePart {
    /// Held tones.
    Harmonic,
    /// Hits, consonants and noise.
    Percussive,
    /// What the left and right channel share.
    Mid,
    /// How the left and right channel differ.
    Side,
}

/// What edits hand on to later edits.
#[derive(Debug, Clone, Default)]
pub struct EditMemory {
    /// The audio last cut or copied.
    pub clipboard: Option<AudioDoc>,
    /// The noise last learned.
    pub noise: Option<NoiseProfile>,
}

/// What an edited and saved file holds.
#[derive(Debug, Clone, PartialEq)]
pub struct EditReport {
    /// Frames per channel.
    pub frames: usize,
    /// Frames per second.
    pub sample_rate: u32,
    /// Channel count.
    pub channels: u16,
    /// Largest absolute sample.
    pub peak: f32,
}

impl FrameRange {
    /// `start..end`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// Frames covered.
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Whether no frame is covered.
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }
}

impl EditOp {
    /// Whether the op changes the audio. Copy and learn only fill the
    /// `EditMemory`.
    pub fn changes_audio(&self) -> bool {
        !matches!(self, Self::Copy { .. } | Self::LearnNoise { .. })
    }

    /// The op with its range and position moved to the nearest zero
    /// crossings of `doc`.
    pub fn snapped(mut self, doc: &AudioDoc) -> Self {
        match &mut self {
            Self::Paste { at } | Self::InsertSilence { at, .. } => *at = doc.zero_crossing(*at),
            Self::Cut { range }
            | Self::Copy { range }
            | Self::Delete { range }
            | Self::Trim { range }
            | Self::Silence { range }
            | Self::Normalize { range, .. }
            | Self::NormalizeLoudness { range, .. }
            | Self::RemoveDc { range }
            | Self::CrossfadeLoop { range, .. }
            | Self::LearnNoise { range }
            | Self::ReduceNoise { range, .. }
            | Self::Reverse { range }
            | Self::Isolate { range, .. }
            | Self::FadeIn { range, .. }
            | Self::FadeOut { range, .. }
            | Self::Gain { range, .. } => *range = doc.snap_range(*range),
        }
        self
    }
}

impl AudioDoc {
    /// Silent audio of `frames` frames.
    pub fn silent(sample_rate: u32, channels: usize, frames: usize) -> Self {
        Self {
            sample_rate,
            planes: vec![vec![0.0; frames]; channels.max(1)],
        }
    }

    /// Copies a decoded buffer.
    pub fn from_buffer(buffer: &SampleBuffer) -> Self {
        let channels = usize::from(buffer.channels.max(1));
        let planes = (0..channels)
            .map(|channel| {
                let start = channel * buffer.frames;
                buffer
                    .data
                    .get(start..start + buffer.frames)
                    .map_or_else(|| vec![0.0; buffer.frames], <[f32]>::to_vec)
            })
            .collect();
        Self {
            sample_rate: buffer.sample_rate,
            planes,
        }
    }

    /// A planar buffer of the audio, for waveform peaks and playback.
    pub fn to_buffer(&self) -> SampleBuffer {
        let data: Vec<f32> = self.planes.iter().flatten().copied().collect();
        SampleBuffer {
            sample_rate: self.sample_rate,
            channels: self.channels(),
            frames: self.frames(),
            data: data.into_boxed_slice(),
        }
    }

    /// Waveform peaks of the audio.
    pub fn peaks(&self) -> WaveformPeaks {
        let planes: Vec<&[f32]> = self.planes.iter().map(Vec::as_slice).collect();
        compute_plane_peaks(&planes, self.frames())
    }

    /// The channels summed at `frame`.
    fn sum_at(&self, frame: usize) -> f32 {
        self.planes
            .iter()
            .filter_map(|plane| plane.get(frame))
            .sum()
    }

    /// Whether the audio crosses zero right before `frame`, or is zero there.
    /// The start and end of the audio count.
    fn crosses_at(&self, frame: usize) -> bool {
        if frame == 0 || frame >= self.frames() {
            return true;
        }
        let (before, after) = (self.sum_at(frame - 1), self.sum_at(frame));
        after == 0.0 || (before < 0.0) != (after < 0.0)
    }

    /// The zero crossing of the summed channels nearest to `frame`, or
    /// `frame` when there is none within `ZERO_SNAP_SECONDS`.
    /// A frame past the end stays, so an edit there still fails.
    pub fn zero_crossing(&self, frame: usize) -> usize {
        if frame > self.frames() {
            return frame;
        }
        let reach = (f64::from(self.sample_rate) * ZERO_SNAP_SECONDS) as usize;
        (0..=reach)
            .find_map(|distance| {
                [frame.checked_sub(distance), frame.checked_add(distance)]
                    .into_iter()
                    .flatten()
                    .filter(|at| *at <= self.frames())
                    .find(|at| self.crosses_at(*at))
            })
            .unwrap_or(frame)
    }

    /// `range` with both ends on zero crossings, or `range` itself when they
    /// would meet.
    pub fn snap_range(&self, range: FrameRange) -> FrameRange {
        let snapped = FrameRange::new(
            self.zero_crossing(range.start),
            self.zero_crossing(range.end),
        );
        if snapped.is_empty() { range } else { snapped }
    }

    /// Frames per channel.
    pub fn frames(&self) -> usize {
        self.planes.first().map_or(0, Vec::len)
    }

    /// Channel count.
    pub fn channels(&self) -> u16 {
        u16::try_from(self.planes.len()).unwrap_or(u16::MAX)
    }

    /// Samples over all channels.
    pub fn samples(&self) -> usize {
        self.frames() * self.planes.len()
    }

    /// The whole audio as a range.
    pub fn all(&self) -> FrameRange {
        FrameRange::new(0, self.frames())
    }

    /// Largest absolute sample in `range`, 0 for an empty one.
    pub fn peak_in(&self, range: FrameRange) -> f32 {
        self.planes
            .iter()
            .filter_map(|plane| plane.get(range.start..range.end))
            .flatten()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
    }

    /// Largest absolute sample.
    pub fn peak(&self) -> f32 {
        self.peak_in(self.all())
    }

    /// Facts for a report.
    pub fn report(&self) -> EditReport {
        EditReport {
            frames: self.frames(),
            sample_rate: self.sample_rate,
            channels: self.channels(),
            peak: self.peak(),
        }
    }
}
