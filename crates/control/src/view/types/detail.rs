//! Detailed views returned by queries and session requests.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{AutomationId, ChannelId, MixerTrackIndex, NoteId, PatternId, Tick};

use super::snapshot::{EffectSummary, MixerTrackTools};
use crate::model::{
    AutomationTargetSpec, CurveSpec, EncoderModeSpec, GlideSpec, LinkCurveSpec, LinkSourceSpec,
    LinkTargetSpec, ParamUnitSpec, ProcessorKindSpec,
};

/// Every note of a pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatternDetail {
    /// Pattern id.
    #[schemars(with = "u32")]
    pub id: PatternId,
    /// Display name.
    pub name: String,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// One lane per channel with notes.
    pub lanes: Vec<LaneDetail>,
}

/// The notes of one channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LaneDetail {
    /// Channel id.
    #[schemars(with = "u32")]
    pub channel: ChannelId,
    /// Notes by start.
    pub notes: Vec<NoteView>,
}

/// One note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NoteView {
    /// Note id.
    #[schemars(with = "u64")]
    pub id: NoteId,
    /// Start in ticks.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// MIDI key.
    pub key: u8,
    /// 0 to 1.
    pub velocity: f32,
    /// -1 to 1.
    pub pan: f32,
    /// Silenced or not.
    pub muted: bool,
    /// Note-off velocity, 0 to 1.
    pub release: f32,
    /// Modulation X, 0 to 1.
    pub mod_x: f32,
    /// Modulation Y, 0 to 1.
    pub mod_y: f32,
    /// Slide or portamento.
    pub glide: GlideSpec,
    /// Color group, 0 to 15.
    pub color: u8,
    /// Detune in cents, -120 to 120.
    #[serde(default)]
    pub fine_pitch: f32,
    /// Note group, absent when ungrouped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// Accent; left out when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accent: bool,
    /// Bend curve as [ticks after the note start, semitones]; left out when
    /// empty, as are the next two.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bend: Vec<(u64, f32)>,
    /// Pressure curve, 0 to 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<(u64, f32)>,
    /// Brightness curve, 0 to 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timbre: Vec<(u64, f32)>,
}

/// One mixer track with effect parameter values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixerTrackDetail {
    /// Mixer track index.
    #[schemars(with = "u16")]
    pub index: MixerTrackIndex,
    /// Display name.
    pub name: String,
    /// Linear gain.
    pub volume: f32,
    /// -1 to 1.
    pub pan: f32,
    /// Silenced or not.
    pub muted: bool,
    /// Soloed or not.
    pub solo: bool,
    /// Track it outputs to.
    #[schemars(with = "u16")]
    pub route_to: MixerTrackIndex,
    /// Phase, swap, separation and FX master switch.
    #[serde(flatten)]
    pub tools: MixerTrackTools,
    /// Channels that feed it.
    #[schemars(with = "Vec<u32>")]
    pub channels: Vec<ChannelId>,
    /// Effects with their saved parameter values.
    pub effects: Vec<EffectDetail>,
    /// Post-fader sends as (destination, level).
    #[schemars(with = "Vec<(u16, f32)>")]
    pub sends: Vec<(MixerTrackIndex, f32)>,
    /// Destinations among `sends` that are sidechain sends (FL's "Sidechain
    /// to this track"): they key effects there and carry no audio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<u16>")]
    pub sidechain_sends: Vec<MixerTrackIndex>,
}

/// One effect slot with saved parameter values. Parameters not listed are at
/// their defaults; the catalog lists names and ranges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EffectDetail {
    /// Slot settings.
    #[serde(flatten)]
    pub slot: EffectSummary,
    /// Saved values as (parameter id, value).
    pub params: Vec<(u32, f64)>,
}

/// One automation envelope with its points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AutomationDetail {
    /// Automation id.
    #[schemars(with = "u32")]
    pub id: AutomationId,
    /// Display name.
    pub name: String,
    /// What it drives.
    pub target: AutomationTargetSpec,
    /// Points by time.
    pub points: Vec<PointView>,
}

/// One automation point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PointView {
    /// Ticks from the envelope start.
    #[schemars(with = "u64")]
    pub time: Tick,
    /// Knob position, 0 to 1.
    pub value: f32,
    /// Segment shape.
    pub curve: CurveSpec,
    /// Segment bend.
    pub tension: f32,
}

/// A processor kind that can be added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProcessorView {
    /// Id to pass to commands.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Maker.
    pub vendor: String,
    /// Instrument or effect.
    pub kind: ProcessorKindSpec,
}

/// One processor parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ParamView {
    /// Id to pass to `set_processor_param`.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
    /// Value of a fresh instance.
    pub default: f64,
    /// Current value.
    pub value: f64,
    /// Current value as the editor shows it.
    pub display: String,
    /// Unit of a numeric parameter; absent for plain numbers and choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<ParamUnitSpec>,
    /// Labels of a choice or on/off parameter, one per value from `min`.
    /// Empty for numeric parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

/// One gain meter an effect names itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GainMeterView {
    /// Name under the meter.
    pub label: String,
    /// Gain in dB: below zero is reduction, above zero is boost.
    pub db: f32,
}

/// One spectrum band of a visualizer readout.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SpectrumBandView {
    /// Centre frequency in hertz (geometric mean of the band edges).
    pub hz: f32,
    /// Loudest bin in the band, in dBFS; a full-scale sine reads about 0.
    pub db: f32,
}

/// A library folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FolderView {
    /// Name shown in the browser.
    pub name: String,
    /// Location on disk.
    pub path: PathBuf,
}

/// A library file or folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EntryView {
    /// File or folder name.
    pub name: String,
    /// Absolute path.
    pub path: PathBuf,
    /// What it is.
    pub kind: EntryKindView,
}

/// What a library entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntryKindView {
    /// A folder.
    Folder,
    /// A playable audio file.
    Audio,
    /// A processor preset.
    Preset,
    /// An SFZ or SF2 instrument patch, for an Atlas layer.
    Patch,
    /// A project file.
    Project,
}

/// Properties of an audio file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SampleInfoView {
    /// File read.
    pub path: PathBuf,
    /// Container or codec name.
    pub format: String,
    /// Channel count.
    pub channels: u16,
    /// Frames per second.
    pub sample_rate: u32,
    /// Length in seconds.
    pub duration_secs: f64,
}

/// What a render wrote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RenderReport {
    /// File written.
    pub path: PathBuf,
    /// Sample rate of the file.
    pub sample_rate: u32,
    /// Frames written.
    pub frames: u64,
    /// Length in seconds.
    pub seconds: f64,
    /// Highest absolute sample value; 1.0 is full scale.
    pub peak: f32,
    /// Loudness measured after the level gain.
    pub loudness: LoudnessReport,
    /// Samples whose files could not be decoded and played silent.
    pub skipped_samples: Vec<PathBuf>,
}

/// BS.1770 loudness of a rendered file, measured on the float mix after
/// the level gain and before dither and encoding. Lossy formats can move
/// the true peak a little.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LoudnessReport {
    /// Gated integrated loudness in LUFS; null when everything is below the
    /// -70 LUFS gate.
    pub integrated_lufs: Option<f32>,
    /// 4x oversampled true peak in dBTP; null for silence.
    pub true_peak_dbtp: Option<f32>,
    /// Gain the level setting applied, in dB.
    pub gain_db: f32,
}

impl From<&studio_engine::ExportReport> for LoudnessReport {
    fn from(report: &studio_engine::ExportReport) -> Self {
        Self {
            integrated_lufs: report.loudness.integrated_lufs,
            true_peak_dbtp: report.loudness.true_peak_dbtp,
            gain_db: report.gain_db,
        }
    }
}

/// One file of a stem render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StemReport {
    /// Mixer track rendered; 0 is the master mix.
    #[schemars(with = "u16")]
    pub track: MixerTrackIndex,
    /// Track name.
    pub name: String,
    /// File written.
    pub path: PathBuf,
    /// Frames written.
    pub frames: u64,
    /// Length in seconds.
    pub seconds: f64,
    /// Highest absolute sample value; 1.0 is full scale.
    pub peak: f32,
    /// Loudness measured after the level gain.
    pub loudness: LoudnessReport,
}

/// What a stem render wrote: the master mix first, then one file per
/// mixer track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StemsReport {
    /// Sample rate of every file.
    pub sample_rate: u32,
    /// Files written.
    pub stems: Vec<StemReport>,
    /// Samples whose files could not be decoded and played silent.
    pub skipped_samples: Vec<PathBuf>,
}

/// Headless session state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SessionStatus {
    /// File the project was opened from or saved to.
    pub path: Option<PathBuf>,
    /// Whether there are unsaved changes.
    pub dirty: bool,
    /// Steps available to undo.
    pub undo_steps: usize,
    /// Whether this is the running app.
    pub live: bool,
    /// The running app's audio engine; null in headless mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<super::ui::EngineHealth>,
}

/// One MIDI controller link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ControllerLinkView {
    /// Controller number or note key, 0 to 127; 0 for pitch_bend.
    pub cc: u8,
    /// MIDI channel 0 to 15, or null for every channel.
    pub midi_channel: Option<u8>,
    /// Kind of message the link listens to.
    pub source: LinkSourceSpec,
    /// What the control moves.
    pub target: LinkTargetSpec,
    /// Knob position at the control's lowest value.
    pub min: f32,
    /// Knob position at the control's highest value.
    pub max: f32,
    /// Mapping formula.
    pub curve: LinkCurveSpec,
    /// Soft takeover.
    pub pickup: bool,
    /// Absolute or relative encoder code.
    pub encoder: EncoderModeSpec,
    /// The value is sent back to the controller when it moves.
    pub feedback: bool,
    /// False when the channel, mixer track or processor it moves is gone;
    /// such a link does nothing.
    pub target_exists: bool,
}

/// One sung note. Times are seconds in the result.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PitchNoteView {
    /// Start.
    pub start: f64,
    /// End.
    pub end: f64,
    /// Pitch as sung, in MIDI keys.
    pub sung: f64,
    /// Pitch after the edits.
    pub pitch: f64,
}
