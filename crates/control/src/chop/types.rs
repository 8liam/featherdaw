//! Chop and analysis requests and results.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, ClipId, MixerTrackIndex};

use crate::command::SliceSpec;

/// Audio to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum AudioSourceSpec {
    /// A whole file.
    File {
        /// Absolute path.
        path: PathBuf,
    },
    /// The part of a file an audio clip plays.
    Clip {
        /// Audio clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
    },
    /// The sample of a sampler, audio clip or slicer channel.
    Channel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
}

/// An analysis request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalyzeAudioSpec {
    /// Audio to read.
    pub source: AudioSourceSpec,
    /// How to split it into segments; default syllables.
    #[serde(default = "syllables")]
    pub slicing: SliceSpec,
}

/// A chop request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChopAudioSpec {
    /// Audio to cut.
    pub source: AudioSourceSpec,
    /// Where to cut; default syllables.
    #[serde(default = "syllables")]
    pub slicing: SliceSpec,
    /// Loop Slicer channel to reload; omitted adds one.
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub channel: Option<ChannelId>,
    /// Name of a new channel.
    #[serde(default)]
    pub name: Option<String>,
    /// Mixer track of a new channel; default 0.
    #[serde(default)]
    #[schemars(with = "Option<u16>")]
    pub mixer_track: Option<MixerTrackIndex>,
    /// Which key plays which slice; default chromatic.
    #[serde(default)]
    pub keys: SliceKeysSpec,
    /// Keep the voice's character when slices are pitched; default false.
    #[serde(default)]
    pub keep_formants: bool,
    /// Slice settings, applied in order.
    #[serde(default)]
    pub slices: Vec<SliceEditSpec>,
}

fn syllables() -> SliceSpec {
    SliceSpec::Syllables {
        sensitivity: None,
        min_length_ms: None,
    }
}

/// Which key plays which slice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SliceKeysSpec {
    /// Slice n on base key + n.
    #[default]
    Chromatic,
    /// Each slice on its detected note, tuned to it; unpitched slices above.
    Pitch,
}

/// Settings of one slice, or of all. Omitted ones stay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SliceEditSpec {
    /// Slice from 0; omitted means all.
    #[serde(default)]
    pub slice: Option<usize>,
    /// Play backwards.
    #[serde(default)]
    pub reverse: Option<bool>,
    /// -24 to 24.
    #[serde(default)]
    pub semitones: Option<f64>,
    /// -100 to 100.
    #[serde(default)]
    pub cents: Option<f64>,
    /// Formant shift, -12 to 12 semitones.
    #[serde(default)]
    pub formant: Option<f64>,
    /// Length ratio, 0.25 to 4, at the same pitch.
    #[serde(default)]
    pub stretch: Option<f64>,
    /// 0 to 1.
    #[serde(default)]
    pub gain: Option<f64>,
    /// 0 to 1000.
    #[serde(default)]
    pub fade_in_ms: Option<f64>,
    /// 0 to 1000.
    #[serde(default)]
    pub fade_out_ms: Option<f64>,
}

/// What an analysis found. Times are seconds from the start of the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AudioAnalysisView {
    /// File read.
    pub path: PathBuf,
    /// Part of the file read.
    pub start: f64,
    /// End of that part.
    pub end: f64,
    /// File sample rate.
    pub sample_rate: u32,
    /// Tempo, when there is a steady beat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// Confidence of `bpm`, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm_confidence: Option<f64>,
    /// Key, such as "A minor".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Confidence of `key`, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_confidence: Option<f64>,
    /// Integrated loudness in LUFS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lufs: Option<f64>,
    /// Sample peak in dBFS.
    pub peak_db: f64,
    /// Transients, the first 256.
    pub onsets: Vec<f64>,
    /// The parts the slicing gives, in order.
    pub segments: Vec<SegmentView>,
}

/// One part of the audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SegmentView {
    /// First second.
    pub start: f64,
    /// Last second.
    pub end: f64,
    /// RMS in dBFS.
    pub db: f64,
    /// Nearest MIDI note, when it holds a pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<u8>,
    /// Offset from `note`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents: Option<i32>,
}

/// One slice of a chop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChopSliceView {
    /// First second in the file.
    pub start: f64,
    /// Last second.
    pub end: f64,
    /// MIDI key that plays it; none past key 127.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
}
