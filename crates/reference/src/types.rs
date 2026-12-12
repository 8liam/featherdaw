//! Request, profile and response types. Each request is one MCP tool's input.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_analysis::song::{BandLevels, SectionRole, SongAnalysis};
use studio_compose::{Chord, Genre, Key};
use studio_mixassist::{ApplyResponse, CommandPlan};

/// Values the client knows better than the analyzer. Each replaces the
/// analyzed value and gets confidence 1.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    /// Tempo in BPM.
    #[serde(default)]
    pub bpm: Option<f32>,
    /// Key, such as `{"root": "A", "scale": "minor"}`.
    #[serde(default)]
    pub key: Option<Key>,
    /// Genre whose defaults (voicing, rhythms, sounds) to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Chord loop as numerals in the key, such as `i-VI-III-VII`.
    #[serde(default)]
    pub progression: Option<String>,
    /// Time signature. The analyzer assumes 4/4; bars keep 4 beats of the
    /// analysis and patterns use the numerator's beats.
    #[serde(default)]
    pub time_signature: Option<Meter>,
    /// The analyzer read double tempo: halve the tempo, bar counts and chord
    /// lengths, and stretch the drum grid over two analyzed bars.
    #[serde(default)]
    pub half_time: Option<bool>,
}

/// A time signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Meter {
    /// Beats per bar, 1 to 32.
    pub numerator: u8,
    /// Beat unit, a power of two up to 32.
    pub denominator: u8,
}

/// Where a profile value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Measured by the song analyzer.
    Analyzed,
    /// Given by the client.
    Override,
    /// Worked out from analyzed values (genre guess, sound roles).
    Derived,
    /// Nothing usable was found; a genre default stands in.
    Default,
}

/// A profile value with how far to trust it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Field<T> {
    /// The value.
    pub value: T,
    /// 0 to 1. Overrides are 1, defaults 0.
    pub confidence: f32,
    /// Where it comes from.
    pub source: Source,
}

impl<T> Field<T> {
    /// A field.
    pub fn new(value: T, confidence: f32, source: Source) -> Self {
        Self {
            value,
            confidence: confidence.clamp(0.0, 1.0),
            source,
        }
    }

    /// An override, confidence 1.
    pub fn given(value: T) -> Self {
        Self::new(value, 1.0, Source::Override)
    }
}

/// A part of the arrangement: one channel each.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// Kick drum.
    Kick,
    /// Snare or clap on the back beat.
    Snare,
    /// Hats.
    Hats,
    /// Bass line.
    Bass,
    /// Chords.
    Chords,
    /// New lead melody (never transcribed from the reference).
    Lead,
}

impl Part {
    /// Every part, in channel order.
    pub const ALL: [Self; 6] = [
        Self::Kick,
        Self::Snare,
        Self::Hats,
        Self::Bass,
        Self::Chords,
        Self::Lead,
    ];

    /// Name used for channels and messages.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::Hats => "hats",
            Self::Bass => "bass",
            Self::Chords => "chords",
            Self::Lead => "lead",
        }
    }

    /// Whether the part is a drum voice.
    pub const fn is_drum(self) -> bool {
        matches!(self, Self::Kick | Self::Snare | Self::Hats)
    }
}

/// The reference's chord loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChordLoop {
    /// Numerals in the profile key, such as `i-VI-III-VII`; parses with
    /// chord_progression.
    pub numerals: String,
    /// Chord symbols, such as `Am`.
    pub names: Vec<String>,
    /// The chords.
    pub chords: Vec<Chord>,
    /// Beats each chord lasts.
    pub beats_per_chord: u32,
}

/// The reference's drum pattern, one bar of sixteenths, cleaned of leakage
/// between bands. Values are hit probabilities 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DrumStyle {
    /// Kick steps.
    pub kick: Vec<f32>,
    /// Snare or clap steps.
    pub snare: Vec<f32>,
    /// Hat steps.
    pub hats: Vec<f32>,
    /// 0 straight to 1 full triplet feel.
    pub swing: f32,
    /// Kick on all four beats and little else.
    pub four_on_the_floor: bool,
}

/// How the reference bass moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BassStyle {
    /// 0 root notes on the beat to 1 busy.
    pub busyness: f32,
    /// Per beat of each chord: semitones above the chord root, null for a
    /// rest. `None` when the bass line is unclear.
    pub beats: Option<Vec<Option<i8>>>,
}

/// One section of the reference, as the new song will mirror it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SectionPlan {
    /// First bar.
    pub start_bar: u32,
    /// Length in bars.
    pub bars: u32,
    /// Likely role.
    pub role: SectionRole,
    /// Sections that sound alike share a letter.
    pub group: String,
    /// Mean energy 0 to 1.
    pub energy: f32,
    /// Parts that play.
    pub parts: Vec<Part>,
    /// Sound roles of those parts (palette names such as `kick` or `pad`).
    pub roles: Vec<String>,
    /// How sure the analyzer is of the boundary at `start_bar`.
    pub confidence: f32,
}

/// The palette role chosen for a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartSound {
    /// The part.
    pub part: Part,
    /// Palette role, such as `sub_bass` or `keys`.
    pub role: String,
}

/// Sound choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Sounds {
    /// 0 dark to 1 bright, from the spectral centroid.
    pub brightness: f32,
    /// 0 to 1: share of the reference's energy that is sustained.
    pub sustain: f32,
    /// One palette role per part.
    pub parts: Vec<PartSound>,
}

/// Mix targets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixTargets {
    /// Integrated loudness, null when unknown.
    pub integrated_lufs: Option<f32>,
    /// Peak minus RMS in dB.
    pub crest_db: f32,
    /// Band balance relative to the loudest band.
    pub bands: BandLevels,
    /// Spectral slope in dB per octave.
    pub tilt_db_per_octave: f32,
    /// Side to mid energy ratio.
    pub stereo_width: f32,
}

/// What a new song takes from a reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StyleProfile {
    /// Tempo in BPM.
    pub tempo: Field<f32>,
    /// Time signature.
    pub meter: Field<Meter>,
    /// Key.
    pub key: Field<Key>,
    /// Nearest compose genre; picks defaults only.
    pub genre: Field<Genre>,
    /// Chord loop.
    pub progression: Field<ChordLoop>,
    /// Drum pattern.
    pub drums: Field<DrumStyle>,
    /// Bass movement.
    pub bass: Field<BassStyle>,
    /// Sections in order, covering the song.
    pub arrangement: Field<Vec<SectionPlan>>,
    /// Sound roles.
    pub sounds: Field<Sounds>,
    /// Mix targets.
    pub mix: Field<MixTargets>,
    /// Energy 0 to 1 of every bar.
    pub energy_curve: Vec<f32>,
    /// What the analyzer or the profile was unsure about.
    pub warnings: Vec<String>,
}

/// How closely the new song follows the reference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Similarity {
    /// The reference grid and bass pattern exactly, no fills, held chords
    /// when the reference is sustained.
    #[default]
    Close,
    /// The reference grid as probabilities, genre fills, crashes and rhythms.
    Loose,
}

/// Planner options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanOptions {
    /// Same seed, same song. Defaults to 0.
    #[serde(default)]
    pub seed: u64,
    /// close (default) or loose.
    #[serde(default)]
    pub similarity: Similarity,
    /// Build at most this many bars of the arrangement.
    #[serde(default)]
    pub bars: Option<u32>,
    /// Parts to build; defaults to every part the reference has, plus a
    /// lead in the drops when the analyzer heard none.
    #[serde(default)]
    pub parts: Option<Vec<Part>>,
    /// Add the master EQ, soft clipper and limiter aimed at the reference
    /// loudness; defaults to true.
    #[serde(default)]
    pub master: Option<bool>,
}

/// Input of `analyze_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnalyzeRequest {
    /// Absolute path to the reference audio file (wav, flac, mp3, ogg).
    pub path: PathBuf,
    /// Values that replace analyzed ones.
    #[serde(default)]
    pub overrides: Overrides,
}

/// Output of `analyze_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AnalyzeResponse {
    /// The style profile with confidences.
    pub profile: StyleProfile,
    /// The raw song analysis.
    pub analysis: SongAnalysis,
    /// The profile as text.
    pub summary: String,
}

/// Input of `plan_from_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanRequest {
    /// Absolute path to the reference audio file.
    pub path: PathBuf,
    /// Values that replace analyzed ones.
    #[serde(default)]
    pub overrides: Overrides,
    /// Planner options.
    #[serde(default)]
    pub options: PlanOptions,
}

/// Output of `plan_from_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlanResponse {
    /// The style profile the plan follows.
    pub profile: StyleProfile,
    /// Staged commands; apply with mix_apply_suggestions.
    pub plan: CommandPlan,
    /// What the plan does, as text.
    pub summary: String,
}

/// Input of `build_from_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BuildRequest {
    /// Absolute path to the reference audio file.
    pub path: PathBuf,
    /// Values that replace analyzed ones.
    #[serde(default)]
    pub overrides: Overrides,
    /// Planner options.
    #[serde(default)]
    pub options: PlanOptions,
    /// Append the mix assistant's plan aimed at the reference loudness;
    /// defaults to false (it renders every insert, which takes a while).
    #[serde(default)]
    pub mix: Option<bool>,
}

/// Output of `build_from_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BuildResponse {
    /// The plan that was applied.
    pub planned: PlanResponse,
    /// One response per stage.
    pub applied: ApplyResponse,
}

/// Input of `compare_to_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareRequest {
    /// Absolute path to the reference audio file.
    pub path: PathBuf,
    /// Values that replace analyzed ones in the reference profile.
    #[serde(default)]
    pub overrides: Overrides,
    /// An existing render to compare (absolute audio file path); omitted
    /// renders the open project.
    #[serde(default)]
    pub rendered_path: Option<PathBuf>,
}

/// One scored dimension.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DimensionScore {
    /// Dimension name.
    pub name: String,
    /// 0 to 1.
    pub score: f32,
    /// Share of the total, in points.
    pub weight: f32,
    /// Reference value, as text.
    pub reference: String,
    /// Rendered value, as text.
    pub rendered: String,
}

/// Raw differences, rendered minus reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Diffs {
    /// Tempo difference in BPM.
    pub tempo_bpm: f32,
    /// Same tonic and mode.
    pub key_match: bool,
    /// Share of loop chords that match, best rotation, 0 to 1.
    pub chord_loop_match: f32,
    /// Mean absolute difference of the cleaned drum grids, 0 to 1.
    pub drum_grid_distance: f32,
    /// Pearson correlation of the bar energy curves, -1 to 1.
    pub energy_correlation: f32,
    /// Band level differences in dB.
    pub band_db: BandLevels,
    /// Loudness difference in LU, null when either is unknown.
    pub loudness_lu: Option<f32>,
    /// Width difference.
    pub width: f32,
}

/// A suggested tool call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Suggestion {
    /// Tool to call.
    pub tool: String,
    /// Its arguments.
    pub arguments: serde_json::Value,
    /// Why, in plain words.
    pub reason: String,
}

/// Output of `compare_to_reference`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CompareResponse {
    /// 0 to 100.
    pub score: f32,
    /// Per dimension.
    pub dimensions: Vec<DimensionScore>,
    /// Raw differences.
    pub diffs: Diffs,
    /// Concrete next steps.
    pub suggestions: Vec<Suggestion>,
    /// The render's profile.
    pub rendered: StyleProfile,
    /// The comparison as text.
    pub summary: String,
}

/// Name, description and input schema of one MCP tool.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    /// Tool name.
    pub name: &'static str,
    /// Tool description.
    pub description: String,
    /// JSON Schema of the input.
    pub input_schema: serde_json::Value,
}
