//! Settings and specs carried by commands.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    ChannelId, ClipId, MixerTrackIndex, NoteId, PatternId, PlaylistTrackId, Rgb, Tick,
};

use crate::model::{
    ArpSpec, AutomationTargetSpec, ChannelIconSpec, CurveSpec, GlideSpec, TrackModeSpec,
};

/// One channel setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum ChannelSetting {
    /// Display name.
    Name(String),
    /// Color as #rrggbb.
    Color(#[schemars(with = "String")] Rgb),
    /// Linear gain, 0 to 1.25 (1 is unity).
    Volume(f32),
    /// -1 (left) to 1 (right).
    Pan(f32),
    /// Silenced or not.
    Muted(bool),
    /// Mixer track index the channel feeds: 0 is master, inserts 1 to 32.
    MixerTrack(#[schemars(with = "u16")] MixerTrackIndex),
    /// New audio file for a sampler channel, or for a Sampler
    /// (`openstudio.sampler`) or Grain Cloud (`openstudio.grain`) instrument
    /// channel: an absolute path inside a library folder.
    Sample(PathBuf),
    /// MIDI key, 0 to 127, that plays a sampler's sample unpitched.
    RootKey(u8),
    /// Patch of one layer of an Atlas (`openstudio.atlas`) instrument channel.
    AtlasLayer(AtlasLayerSpec),
    /// Wavetable file of a Prism or Wavetable oscillator.
    PrismWavetable(PrismWavetableSpec),
    /// Cut group, 0 to 99, this channel's notes silence: every channel whose
    /// cut_by is the same group stops. 0 is none.
    Cut(u8),
    /// Cut group, 0 to 99, that silences this channel. 0 is none. An open
    /// and a closed hi-hat that both have cut 1 and cut_by 1 choke each other.
    CutBy(u8),
    /// FL's Cut itself: each note silences this channel's earlier notes. On
    /// puts cut and cut_by on the lowest group no other channel uses (or
    /// keeps a group already shared by both); off sets both to 0 when they
    /// match.
    CutItself(bool),
    /// One note at a time: a new note releases the ones still sounding.
    Mono(bool),
    /// Each note glides in pitch from the previous one. Sampler channels
    /// glide, and so do instruments that read note glides (Thump, Synth);
    /// other instruments only follow mono.
    Porta(bool),
    /// Portamento glide time in milliseconds, 0 to 5000.
    SlideMs(f32),
    /// Share of the global swing this channel follows, 0 (straight) to 1
    /// (FL's channel Swing mix). New channels have 1.
    SwingMix(f32),
    /// How late the notes play, 0 to 1 step.
    TimeShift(f32),
    /// Arpeggiator settings; fields left out keep their value.
    Arp(ArpSpec),
    /// Mixer track (0 is master, inserts 1 to 32) whose note-reading
    /// effects also get this instrument channel's notes, scheduled and live,
    /// like FL's channel MIDI out into Pitcher: a pitch corrector there in
    /// MIDI target mode pulls the voice to the held note. The channel's own
    /// instrument still plays them (mute it to hear only the voice). Null
    /// stops forwarding. Instrument channels only.
    NoteTarget(#[schemars(with = "Option<u16>")] Option<MixerTrackIndex>),
    /// Children of a layer channel, in order; each must be an existing
    /// channel that is not a layer.
    LayerChildren(#[schemars(with = "Vec<u32>")] Vec<ChannelId>),
    /// Button icon.
    Icon(ChannelIconSpec),
    /// Mute lock: solos skip it.
    MuteLocked(bool),
    /// Steps the channel loops over in every pattern, 1 to 512, so lanes of
    /// different lengths play against each other; null follows the pattern.
    LoopSteps(Option<u32>),
    /// loop_steps in bars of the time signature.
    LoopBars(u32),
    /// loop_steps in beats of the time signature.
    LoopBeats(u32),
    /// Rack filter group name, up to 32 characters; null is unsorted.
    Group(Option<String>),
}

/// The patch one Atlas layer plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AtlasLayerSpec {
    /// Layer, 0 to 3.
    pub layer: u8,
    /// New patch, or null to empty the layer.
    pub patch: Option<AtlasPatchSpec>,
}

/// The wavetable file one or both oscillators of a Prism or Wavetable import.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrismWavetableSpec {
    /// Oscillator: a (Wavetable: 1), b (2) or both.
    pub oscillator: PrismOscillator,
    /// Audio file inside a library folder (frames of 2048 samples, or one
    /// cycle), which also selects the oscillator's Imported table; null
    /// clears it.
    pub file: Option<PathBuf>,
}

/// A Prism oscillator, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrismOscillator {
    /// Oscillator A.
    A,
    /// Oscillator B.
    B,
    /// Both oscillators.
    Both,
}

impl PrismOscillator {
    /// The oscillator index, none for both.
    pub fn index(self) -> Option<usize> {
        match self {
            Self::A => Some(0),
            Self::B => Some(1),
            Self::Both => None,
        }
    }
}

/// Where an Atlas layer's patch comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AtlasPatchSpec {
    /// A built-in patch by name, such as Glass Keys, Air Choir or Music
    /// Box. An unknown name fails with the full list.
    Builtin {
        /// Patch name.
        name: String,
    },
    /// An .sfz or .sf2 file inside a library folder, from browse_library
    /// (kind patch).
    File {
        /// Absolute path.
        path: PathBuf,
        /// SF2 preset index in file order, from 0; defaults to 0. Ignored for SFZ.
        #[serde(default)]
        preset: Option<u16>,
    },
}

/// Where a preset comes from. Reads a bare string as a factory preset id,
/// so `"Instruments/Synth/Clean Sine Sub"` and
/// `{"kind": "factory", "id": "Instruments/Synth/Clean Sine Sub"}` are the
/// same preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", from = "PresetInput")]
pub enum PresetSpec {
    /// A factory preset by its stable id, from list_presets, such as
    /// "Instruments/Synth/Clean Sine Sub".
    Factory {
        /// Preset id.
        id: String,
    },
    /// A user `.ospreset` file.
    File {
        /// Absolute path.
        path: PathBuf,
    },
}

/// How far randomize_processor moves the parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RandomAmountSpec {
    /// Nudge continuous knobs a little; choices and switches stay.
    Subtle,
    /// Any value in each range; feedback and resonance stay below the top.
    Wild,
}

impl From<RandomAmountSpec> for studio_plugin::RandomAmount {
    fn from(amount: RandomAmountSpec) -> Self {
        match amount {
            RandomAmountSpec::Subtle => Self::Subtle,
            RandomAmountSpec::Wild => Self::Wild,
        }
    }
}

/// A change to a saved preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum PresetChange {
    /// Rename a user preset: the name inside and the file name.
    Rename {
        /// New name, 1 to 64 characters.
        name: String,
    },
    /// Delete a user preset file.
    Delete,
    /// Star or unstar a factory or user preset.
    Favourite {
        /// True stars it, false unstars it.
        favourite: bool,
    },
}

/// The accepted shapes of a preset argument.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum PresetInput {
    /// A factory preset id from list_presets, such as
    /// "Instruments/Synth/Clean Sine Sub".
    FactoryId(String),
    /// A factory preset or user preset file, by kind.
    Tagged(TaggedPreset),
}

/// The object form of a preset argument.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum TaggedPreset {
    /// A factory preset by its stable id, from list_presets.
    Factory {
        /// Preset id.
        id: String,
    },
    /// A user `.ospreset` file.
    File {
        /// Absolute path.
        path: PathBuf,
    },
}

impl From<String> for PresetSpec {
    /// A factory preset by id.
    fn from(id: String) -> Self {
        Self::Factory { id }
    }
}

impl From<&str> for PresetSpec {
    /// A factory preset by id.
    fn from(id: &str) -> Self {
        Self::Factory { id: id.to_owned() }
    }
}

impl From<PresetInput> for PresetSpec {
    fn from(input: PresetInput) -> Self {
        match input {
            PresetInput::FactoryId(id) | PresetInput::Tagged(TaggedPreset::Factory { id }) => {
                Self::Factory { id }
            }
            PresetInput::Tagged(TaggedPreset::File { path }) => Self::File { path },
        }
    }
}

/// One pattern setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum PatternSetting {
    /// Display name.
    Name(String),
    /// Color as #rrggbb.
    Color(#[schemars(with = "String")] Rgb),
    /// Fixed length in steps of 24 ticks (16 per 4/4 bar), or null to
    /// follow the notes.
    LengthSteps(Option<u32>),
}

/// One playlist track setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum PlaylistTrackSetting {
    /// Display name.
    Name(String),
    /// Color as #rrggbb.
    Color(#[schemars(with = "String")] Rgb),
    /// Silenced or not.
    Muted(bool),
    /// Track mode: normal, audio or instrument.
    Mode(TrackModeSpec),
    /// Mute lock: solos skip it.
    MuteLocked(bool),
    /// Header icon.
    Icon(ChannelIconSpec),
    /// Sub-track of the track above.
    Grouped(bool),
}

/// One peak controller setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum PeakControllerSetting {
    /// Display name.
    Name(String),
    /// Mixer track whose level is followed, after its effects and before
    /// its fader: 0 is master, inserts are 1 to 32.
    Source(#[schemars(with = "u16")] MixerTrackIndex),
    /// Knob position the targets sit at in silence, 0 to 1.
    Base(f32),
    /// How far a full-scale level moves the targets from base, -1 to 1;
    /// negative values duck.
    Volume(f32),
    /// Level curve bend, -1 to 1; 0 is linear, positive responds later.
    Tension(f32),
    /// Follower rise time, 0 to 5000 ms.
    AttackMs(f32),
    /// Follower fall time, 0 to 5000 ms.
    ReleaseMs(f32),
}

/// One mixer track setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum MixerSetting {
    /// Display name.
    Name(String),
    /// Color as #rrggbb.
    Color(#[schemars(with = "String")] Rgb),
    /// Linear gain, 0 to 2 (1 is unity, 2 is about +6 dB).
    Volume(f32),
    /// -1 (left) to 1 (right).
    Pan(f32),
    /// Silenced or not.
    Muted(bool),
    /// Soloed or not.
    Solo(bool),
    /// Track this one outputs to; must not loop. Default 0 (master).
    RouteTo(#[schemars(with = "u16")] MixerTrackIndex),
    /// Polarity of both sides flipped or not.
    PhaseInverted(bool),
    /// Left and right swapped or not.
    SwapStereo(bool),
    /// Stereo width, -1 (mono) to 1 (side doubled); 0 leaves it unchanged.
    StereoSeparation(f32),
    /// FX master switch: true skips the effect chain.
    EffectsBypassed(bool),
    /// Armed for recording. Inserts only; audio records the input of the
    /// first armed insert with one.
    Armed(bool),
    /// Input pair, 0 (inputs 1 and 2) to 15, or null. Inserts only.
    Input(Option<u8>),
    /// Input monitoring: off, on or auto (while armed). Inserts only.
    Monitor(MonitorModeSpec),
    /// True prints effects into takes. Inserts only.
    RecordWet(bool),
    /// Name icon.
    Icon(ChannelIconSpec),
}

/// When a mixer track plays its live input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonitorModeSpec {
    /// Never.
    #[default]
    Off,
    /// Always.
    On,
    /// While the track is armed.
    Auto,
}

impl From<MonitorModeSpec> for studio_core::MonitorMode {
    fn from(mode: MonitorModeSpec) -> Self {
        match mode {
            MonitorModeSpec::Off => Self::Off,
            MonitorModeSpec::On => Self::On,
            MonitorModeSpec::Auto => Self::Auto,
        }
    }
}

impl From<studio_core::MonitorMode> for MonitorModeSpec {
    fn from(mode: studio_core::MonitorMode) -> Self {
        match mode {
            studio_core::MonitorMode::Off => Self::Off,
            studio_core::MonitorMode::On => Self::On,
            studio_core::MonitorMode::Auto => Self::Auto,
        }
    }
}

/// One effect slot setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum EffectSetting {
    /// Whether the effect runs.
    Enabled(bool),
    /// Wet share, 0 (dry) to 1 (wet).
    Mix(f32),
    /// Name shown in the slot; empty restores the processor's name.
    Name(String),
}

/// A note to write.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteSpec {
    /// Start in ticks from the pattern start (not the song start).
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in ticks, at least 1.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// MIDI key, 0 to 127; 60 is middle C.
    pub key: u8,
    /// 0 to 1; defaults to 0.8.
    #[serde(default)]
    pub velocity: Option<f32>,
    /// -1 to 1; defaults to 0.
    #[serde(default)]
    pub pan: Option<f32>,
    /// Note-off velocity, 0 to 1; defaults to 0.5.
    #[serde(default)]
    pub release: Option<f32>,
    /// Modulation X (FL: filter cutoff), 0 to 1; defaults to 0.5.
    #[serde(default)]
    pub mod_x: Option<f32>,
    /// Modulation Y (FL: filter resonance), 0 to 1; defaults to 0.5.
    #[serde(default)]
    pub mod_y: Option<f32>,
    /// Slide or portamento; defaults to off.
    #[serde(default)]
    pub glide: Option<GlideSpec>,
    /// Color group, 0 to 15; defaults to 0.
    #[serde(default)]
    pub color: Option<u8>,
    /// Detune in cents, -120 to 120; defaults to 0. Samplers and built-in
    /// instruments play it; hosted plugins play the key.
    #[serde(default)]
    pub fine_pitch: Option<f32>,
    /// Note group: notes sharing it select together.
    #[serde(default)]
    pub group: Option<u32>,
    /// Accent: plays 0.25 louder.
    #[serde(default)]
    pub accent: bool,
    /// Pitch curve while the note sounds: [ticks after its start,
    /// semitones -96 to 96] points in time order, joined by lines.
    #[serde(default)]
    #[schemars(with = "Vec<[f32; 2]>")]
    pub bend: Vec<(u64, f32)>,
    /// Pressure curve like bend, 0 to 1.
    #[serde(default)]
    #[schemars(with = "Vec<[f32; 2]>")]
    pub pressure: Vec<(u64, f32)>,
    /// Brightness curve like bend, 0 to 1; 0.5 is neutral.
    #[serde(default)]
    #[schemars(with = "Vec<[f32; 2]>")]
    pub timbre: Vec<(u64, f32)>,
}

/// What transform_steps does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StepOpSpec {
    /// Move every step by `by` steps (negative is left), wrapping.
    Shift {
        /// Steps to move.
        by: i64,
    },
    /// Play the steps back to front.
    Reverse,
    /// Replace the steps with random ones; the same seed gives the same steps.
    Randomize {
        /// Random seed.
        seed: u64,
        /// Share of steps on, 0 to 1; default 0.5.
        #[serde(default)]
        density: Option<f32>,
        /// Velocity, 0 to 1; default 0.8.
        #[serde(default)]
        velocity: Option<f32>,
    },
}

/// How written notes combine with a lane's existing notes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WriteMode {
    /// Keep existing notes.
    #[default]
    Add,
    /// Delete the lane's notes first.
    ReplaceLane,
}

/// Which notes of a lane a command affects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "select", rename_all = "snake_case")]
pub enum NoteSelection {
    /// Every note in the lane.
    #[default]
    All,
    /// Notes that start in `start..end`, ticks from the pattern start.
    Range {
        /// First tick, included.
        #[schemars(with = "u64")]
        start: Tick,
        /// Last tick, excluded.
        #[schemars(with = "u64")]
        end: Tick,
    },
    /// Notes by id.
    Ids {
        /// Note ids from get_pattern.
        #[schemars(with = "Vec<u64>")]
        ids: Vec<NoteId>,
    },
}

/// A pattern clip to place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PatternClipSpec {
    /// Playlist track id from project_snapshot.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Pattern id, from project_snapshot or create_pattern.
    #[schemars(with = "u32")]
    pub pattern: PatternId,
    /// Start in ticks from the song start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in ticks; defaults to the pattern length.
    #[serde(default)]
    #[schemars(with = "Option<u64>")]
    pub length: Option<Tick>,
}

/// New position of a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipMove {
    /// Clip id from project_snapshot.
    #[schemars(with = "u64")]
    pub clip: ClipId,
    /// New start in ticks from the song start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// New playlist track id; omitted keeps the current one.
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub track: Option<PlaylistTrackId>,
}

/// New length of a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipResize {
    /// Clip id from project_snapshot.
    #[schemars(with = "u64")]
    pub clip: ClipId,
    /// New length in ticks, at least 1.
    #[schemars(with = "u64")]
    pub length: Tick,
}

/// An automation envelope point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointSpec {
    /// Ticks from the envelope start (its clip's start), not the song start.
    #[schemars(with = "u64")]
    pub time: Tick,
    /// Knob position, 0 to 1.
    pub value: f32,
    /// Shape of the segment that starts here; defaults to single.
    #[serde(default)]
    pub curve: Option<CurveSpec>,
    /// Bend of that segment, -1 to 1; defaults to 0.
    #[serde(default)]
    pub tension: Option<f32>,
}

/// Where to place a new clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipPlacement {
    /// Playlist track id from project_snapshot.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Start in ticks from the song start.
    #[schemars(with = "u64")]
    pub start: Tick,
}

/// Where audio is cut into slices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum SliceSpec {
    /// One slice per detected transient (default).
    Onsets {
        /// 0 (strongest hits only) to 1; defaults to 0.5.
        #[serde(default)]
        sensitivity: Option<f32>,
        /// Shortest slice, 20 (default) to 5000 ms.
        #[serde(default)]
        min_length_ms: Option<f64>,
    },
    /// Equal parts.
    Grid {
        /// Number of parts, 1 to 64.
        slices: u32,
    },
    /// One slice every so many beats.
    Beats {
        /// Beats per slice, 0.0625 to 64.
        beats: f64,
        /// Loop tempo; defaults to the detected one, else the project's.
        #[serde(default)]
        bpm: Option<f64>,
    },
    /// Exactly these slices: add, move or delete markers.
    Markers {
        /// 1 to 64 slice starts in seconds.
        starts_secs: Vec<f64>,
    },
    /// One slice per syllable or sung note, without the pauses.
    Syllables {
        /// As for onsets.
        #[serde(default)]
        sensitivity: Option<f32>,
        /// As for onsets; at least 80.
        #[serde(default)]
        min_length_ms: Option<f64>,
    },
    /// Exactly these parts, which may leave gaps or overlap.
    Ranges {
        /// 1 to 64 [start, end] pairs in seconds.
        ranges_secs: Vec<(f64, f64)>,
    },
}

/// Which slice each hit of a chop pattern plays, counted from 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChopOrderSpec {
    /// The loop's own order, repeated.
    #[default]
    Original,
    /// These slices, repeated.
    Sequence {
        /// Slice indices.
        slices: Vec<usize>,
    },
    /// Random slices, never one twice in a row.
    Random {
        /// The same seed gives the same slices.
        seed: u64,
        /// Share of hits turned into 1/32 rolls, 0 (default) to 1.
        #[serde(default)]
        roll_chance: Option<f32>,
    },
}

/// A stutter: one hit repeated until the next hit at most.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChopRollSpec {
    /// Hit index from 0.
    pub hit: usize,
    /// 2 to 64.
    pub repeats: u32,
    /// Ticks between repeats: 24 (default) is 1/16, 12 is 1/32.
    #[serde(default)]
    #[schemars(with = "Option<u64>")]
    pub step: Option<Tick>,
    /// Pitch ramp: semitones added per repeat.
    #[serde(default)]
    pub semitones: Option<f64>,
}

/// A chop pattern request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChopPatternSpec {
    /// Loop Slicer channel, as from chop_audio.
    #[schemars(with = "u32")]
    pub channel: ChannelId,
    /// Pattern whose notes for this channel are replaced; omitted adds one.
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub pattern: Option<PatternId>,
    /// Default original.
    #[serde(default)]
    pub order: ChopOrderSpec,
    /// Ticks between hits, default 48 (1/8).
    #[serde(default)]
    #[schemars(with = "Option<u64>")]
    pub grid: Option<Tick>,
    /// Hit starts in ticks instead of a grid.
    #[serde(default)]
    #[schemars(with = "Vec<u64>")]
    pub rhythm: Vec<Tick>,
    /// Ticks to fill; default one pass of the order, or whole bars.
    #[serde(default)]
    #[schemars(with = "Option<u64>")]
    pub length: Option<Tick>,
    /// Semitones per hit, -24 to 24, repeated.
    #[serde(default)]
    pub pitches: Vec<f64>,
    /// Stutters.
    #[serde(default)]
    pub rolls: Vec<ChopRollSpec>,
}

impl Default for SliceSpec {
    fn default() -> Self {
        Self::Onsets {
            sensitivity: None,
            min_length_ms: None,
        }
    }
}

/// Kind of internal controller to create, with what it reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ControllerKindSpec {
    /// Follows a mixer track's level (after its effects, before its fader).
    Peak {
        /// Mixer track: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        source: MixerTrackIndex,
    },
    /// A drawn envelope restarted by each note of a channel.
    Envelope {
        /// Channel id whose notes restart it.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Pitch (output 0) and velocity (output 1) of a channel's last note.
    Keyboard {
        /// Channel id whose notes it follows.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// An expression of knobs a, b, c, time and beat.
    Formula {
        /// The expression; defaults to a sine at one cycle per beat.
        #[serde(default)]
        expression: Option<String>,
    },
    /// A two-axis pad: X is output 0, Y is output 1.
    Xy,
}

/// Waveform of a controller LFO.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LfoShapeSpec {
    /// Sine.
    #[default]
    Sine,
    /// Triangle.
    Triangle,
    /// Rising saw.
    Saw,
    /// Square.
    Square,
}

/// An LFO fill.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LfoFillSpec {
    /// From the envelope start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// After start.
    #[schemars(with = "u64")]
    pub end: Tick,
    /// Wave.
    #[serde(default)]
    pub shape: LfoShapeSpec,
    /// Beats per cycle.
    pub rate: f64,
    /// 0 to 1, default 1.
    #[serde(default)]
    pub amplitude: Option<f32>,
    /// Default 0.5.
    #[serde(default)]
    pub center: Option<f32>,
    /// Cycles, 0 to 1.
    #[serde(default)]
    pub phase: Option<f64>,
    /// -1 to 1.
    #[serde(default)]
    pub tension: Option<f32>,
}

/// A controller LFO, replaced as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LfoSpec {
    /// Waveform; defaults to sine.
    #[serde(default)]
    pub shape: LfoShapeSpec,
    /// Free-running speed, 0.01 to 40 cycles per second; defaults to 1.
    #[serde(default)]
    pub speed_hz: Option<f32>,
    /// Cycle length in beats, 1/16 to 64, to sync to the tempo; while the
    /// song plays the phase follows the playhead. Omit to run free.
    #[serde(default)]
    pub sync_beats: Option<f32>,
    /// Depth, -1 to 1, as a share of the knob range; 0 turns it off.
    pub amount: f32,
}

/// One internal controller setting and its value. Each applies to the
/// kinds named; peak settings are changed with set_peak_controller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum ControllerSetting {
    /// Display name. Any kind.
    Name(String),
    /// LFO added to the output. Peak and envelope.
    Lfo(LfoSpec),
    /// Channel whose notes it follows. Envelope and keyboard.
    Channel(#[schemars(with = "u32")] ChannelId),
    /// The drawn envelope, times in ticks from the note start, at most 64
    /// points. Envelope.
    Points(Vec<PointSpec>),
    /// Index of the point held while the note is held, or null for none.
    /// Envelope.
    Sustain(Option<u16>),
    /// Key at pitch output 0. Keyboard.
    KeyLow(u8),
    /// Key at pitch output 1, above key_low. Keyboard.
    KeyHigh(u8),
    /// The expression. Formula.
    Expression(String),
    /// Input knob a, 0 to 1. Formula.
    A(f32),
    /// Input knob b, 0 to 1. Formula.
    B(f32),
    /// Input knob c, 0 to 1. Formula.
    C(f32),
    /// Horizontal position, 0 to 1. X-Y.
    X(f32),
    /// Vertical position, 0 to 1. X-Y.
    Y(f32),
}

/// A controller output linked to a target, with the knob range it sweeps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ControllerLinkSpec {
    /// What it drives.
    pub target: AutomationTargetSpec,
    /// Output index: 0, or 1 for the Y axis of xy or the velocity of keyboard.
    #[serde(default)]
    pub output: u8,
    /// Knob position at output 0, 0 to 1; defaults to 0.
    #[serde(default)]
    pub min: Option<f32>,
    /// Knob position at output 1, 0 to 1; defaults to 1. Below min inverts.
    #[serde(default)]
    pub max: Option<f32>,
    /// Bend of the output-to-knob curve, -1 to 1; defaults to 0 (linear).
    #[serde(default)]
    pub curve: Option<f32>,
}
