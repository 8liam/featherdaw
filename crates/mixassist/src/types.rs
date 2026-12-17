//! Request and response types. Each request is the input of one MCP tool.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_compose::Genre;
use studio_control::{Command, Response};

/// Commands grouped into stages. A stage refers only to ids created by
/// earlier stages, so each stage can go out as one `apply_batch`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CommandPlan {
    /// Stages in order.
    pub stages: Vec<PlanStage>,
}

impl CommandPlan {
    /// Every command, in order.
    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.stages.iter().flat_map(|stage| stage.commands.iter())
    }
}

/// One undo step's worth of commands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlanStage {
    /// Undo label.
    pub label: String,
    /// Commands in order.
    pub commands: Vec<Command>,
}

/// Responses of an applied plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApplyResponse {
    /// One batch response per stage.
    pub stages: Vec<Response>,
}

/// Input of `mix_apply_suggestions`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MixApplyRequest {
    /// Plan from `mix_analyze` or `set_plan`, optionally edited.
    pub plan: CommandPlan,
}

/// Input of `mix_analyze`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MixAnalyzeRequest {
    /// Master peak before the limiter, in dBFS; defaults to -6.
    #[serde(default)]
    pub target_peak_dbfs: Option<f32>,
    /// Loudness the master chain aims for, in LUFS; defaults to the genre's
    /// target, else -14.
    #[serde(default)]
    pub target_lufs: Option<f32>,
    /// Genre of the song. Aims the master at the genre's loudness (jerk and
    /// rage about -10.5 LUFS), keeps faders at mix level instead of pulling
    /// them down to a quiet peak, and for rap genres keeps kick, snare, clap,
    /// snap, 808, bass and vocal inserts centered by name whatever their
    /// sound class. Without it the generic rules apply.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Suggest a master limiter; defaults to true.
    #[serde(default)]
    pub master_limiter: Option<bool>,
    /// Suggest pan positions; defaults to true.
    #[serde(default)]
    pub pan: Option<bool>,
    /// Suggest low cuts; defaults to true.
    #[serde(default)]
    pub eq: Option<bool>,
    /// Suggest drum compression; defaults to true.
    #[serde(default)]
    pub compression: Option<bool>,
    /// Sample rate of the measurement renders; defaults to 32000.
    #[serde(default)]
    pub measure_sample_rate: Option<u32>,
}

/// Output of `mix_analyze`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixAnalyzeResponse {
    /// Measurements before and after the plan.
    pub report: MixReport,
    /// Suggested commands.
    pub plan: CommandPlan,
    /// The report as text.
    pub summary: String,
}

/// What the mix assistant measured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixReport {
    /// One entry per mixer insert that channels feed.
    pub tracks: Vec<TrackMeasure>,
    /// Master output as the project is now.
    pub master_before: LevelView,
    /// Master input (before its effects) with the plan applied.
    pub master_pre_limiter_after: LevelView,
    /// Master output with the plan applied.
    pub master_after: LevelView,
    /// Tracks that compete in the same band.
    pub masking: Vec<MaskingHint>,
    /// Other observations.
    pub notes: Vec<String>,
}

/// Peak and loudness of a signal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LevelView {
    /// Sample peak in dBFS.
    pub peak_dbfs: f32,
    /// Approximate integrated loudness; null when silent or too short.
    pub loudness_lufs: Option<f32>,
    /// Whether the peak passes full scale.
    pub clipping: bool,
}

/// One mixer insert as measured solo, before the plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TrackMeasure {
    /// Mixer insert index.
    pub track: u16,
    /// Insert name.
    pub name: String,
    /// Sound class guess.
    pub class: SoundClass,
    /// Level of the insert soloed, before the plan.
    pub level: LevelView,
    /// Fader before the plan.
    pub volume_before: f32,
    /// Fader after the plan.
    pub volume_after: f32,
    /// Pan after the plan.
    pub pan_after: f32,
}

/// Frequency band of a masking hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Band {
    /// Below 150 Hz.
    Low,
    /// 150 to 500 Hz.
    Body,
    /// Above 5 kHz.
    High,
}

/// Two tracks with most of their energy in the same band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MaskingHint {
    /// Band they share.
    pub band: Band,
    /// The two mixer inserts.
    pub tracks: [u16; 2],
    /// Advice.
    pub message: String,
}

/// Sound class, as guessed by `studio-analysis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SoundClass {
    /// Kick drum.
    Kick,
    /// Snare drum.
    Snare,
    /// Hand clap.
    Clap,
    /// Hi-hat.
    Hat,
    /// Cymbal.
    Cymbal,
    /// Other percussion.
    Perc,
    /// Bass.
    Bass,
    /// Pitched instrument or pad.
    Tonal,
    /// Voice.
    Vocal,
    /// Effect or texture.
    Fx,
    /// Rhythmic loop.
    Loop,
    /// Nothing to hear.
    Silent,
}

/// Order of the tracks in a set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderStrategy {
    /// Keep the given order.
    AsGiven,
    /// Quiet and slow first, loud and fast last.
    EnergyRising,
    /// Slowest first.
    BpmAscending,
    /// Neighbours on the Camelot wheel, close tempos as a tie-break.
    #[default]
    Harmonic,
    /// Weighs key, tempo and rising energy together.
    Combined,
}

/// Shape of a crossfade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CrossfadeCurve {
    /// Straight volume ramps.
    Linear,
    /// Sine and cosine ramps that keep the summed power level.
    #[default]
    EqualPower,
    /// Equal power, plus a high-pass that swaps the bass at the midpoint.
    BassSwap,
}

/// One input track of a set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTrackInput {
    /// Absolute path to a finished audio file.
    pub path: PathBuf,
    /// Tempo, when the caller knows it better than the detector.
    #[serde(default)]
    pub bpm: Option<f32>,
}

/// Input of `set_plan` and `set_build`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPlanRequest {
    /// Tracks in the order given.
    pub tracks: Vec<SetTrackInput>,
    /// How to order them; defaults to harmonic.
    #[serde(default)]
    pub order: OrderStrategy,
    /// Crossfade length in bars at the outgoing track's tempo; defaults to 8.
    #[serde(default)]
    pub overlap_bars: Option<f32>,
    /// Crossfade shape; defaults to equal power.
    #[serde(default)]
    pub curve: CrossfadeCurve,
    /// Loudness every track is matched to; defaults to the quietest track's.
    #[serde(default)]
    pub target_lufs: Option<f32>,
    /// Put a limiter on master; defaults to true.
    #[serde(default)]
    pub master_limiter: Option<bool>,
    /// Project tempo; defaults to the first track's.
    #[serde(default)]
    pub tempo: Option<f64>,
}

/// Input of `set_build`: the same as `set_plan`.
pub type SetBuildRequest = SetPlanRequest;

/// One track of a planned set, in play order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetTrackView {
    /// Audio file.
    pub path: PathBuf,
    /// Index in the request.
    pub input_index: usize,
    /// Tempo used, after folding into 80 to 160.
    pub bpm: f32,
    /// Whether the tempo was detected (or given) rather than assumed.
    pub bpm_known: bool,
    /// Key, such as "A minor".
    pub key: Option<String>,
    /// Camelot code, such as "8A".
    pub camelot: Option<String>,
    /// Integrated loudness before matching.
    pub loudness_lufs: Option<f32>,
    /// Sample peak in dBFS.
    pub peak_dbfs: f32,
    /// Length in seconds.
    pub duration_secs: f64,
    /// Gain applied to match loudness, in dB.
    pub gain_db: f32,
    /// Mixer insert it plays through.
    pub insert: u16,
    /// Start in ticks.
    pub start_tick: u64,
    /// Start in seconds.
    pub start_secs: f64,
}

/// The crossfade between two neighbouring tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TransitionView {
    /// Position of the outgoing track.
    pub from: usize,
    /// Position of the incoming track.
    pub to: usize,
    /// Crossfade length in seconds.
    pub overlap_secs: f64,
    /// Tempo difference in percent of the outgoing tempo.
    pub bpm_diff_pct: f32,
    /// Steps on the Camelot wheel, when both keys are known.
    pub key_distance: Option<u8>,
    /// Whether the keys are neighbours (distance 1 or less).
    pub harmonic: bool,
    /// Warning, if any.
    pub note: Option<String>,
}

/// Output of `set_plan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetPlanResponse {
    /// Tracks in play order.
    pub tracks: Vec<SetTrackView>,
    /// One entry per crossfade.
    pub transitions: Vec<TransitionView>,
    /// Project tempo.
    pub tempo: f64,
    /// Commands that build the set.
    pub plan: CommandPlan,
    /// Other observations.
    pub notes: Vec<String>,
    /// The plan as text.
    pub summary: String,
}

/// Output of `set_build`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetBuildResponse {
    /// What was planned.
    pub planned: SetPlanResponse,
    /// What applying it returned.
    pub applied: ApplyResponse,
}

/// Input of `set_render`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetRenderRequest {
    /// Absolute path of the WAV file to write.
    pub path: PathBuf,
    /// Frames per second; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
}

/// Output of `set_render`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetRenderResponse {
    /// File written.
    pub path: PathBuf,
    /// Length in seconds, including the render tail.
    pub seconds: f64,
    /// Peak before the WAV writer clamps, in dBFS.
    pub peak_dbfs: f32,
    /// Whether the peak passes full scale.
    pub clipping: bool,
    /// Silent stretches inside the song, before the render tail.
    pub silent_gaps: Vec<GapView>,
}

/// A silent stretch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GapView {
    /// Start in seconds.
    pub start_secs: f64,
    /// End in seconds.
    pub end_secs: f64,
}

/// One MCP tool: name, description and input schema.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    /// Tool name.
    pub name: &'static str,
    /// Tool description.
    pub description: &'static str,
    /// JSON Schema of the input.
    pub input_schema: serde_json::Value,
}
