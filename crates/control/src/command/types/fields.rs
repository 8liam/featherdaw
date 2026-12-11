//! Settings and specs carried by commands.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    ChannelId, ClipId, MixerTrackIndex, NoteId, PatternId, PlaylistTrackId, Rgb, Tick,
};

use crate::model::{ArpSpec, CurveSpec, GlideSpec, TrackModeSpec};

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
    /// New audio file for a sampler channel: an absolute path inside a
    /// library folder.
    Sample(PathBuf),
    /// MIDI key, 0 to 127, that plays a sampler's sample unpitched.
    RootKey(u8),
    /// Patch of one layer of an Atlas (`openstudio.atlas`) instrument channel.
    AtlasLayer(AtlasLayerSpec),
    /// Cut group, 0 to 99, this channel's notes silence: every channel whose
    /// cut_by is the same group stops. 0 is none.
    Cut(u8),
    /// Cut group, 0 to 99, that silences this channel. 0 is none. An open
    /// and a closed hi-hat that both have cut 1 and cut_by 1 choke each other.
    CutBy(u8),
    /// One note at a time: a new note releases the ones still sounding.
    Mono(bool),
    /// Each note glides in pitch from the previous one. Sampler channels
    /// glide; instrument channels only follow mono.
    Porta(bool),
    /// Portamento glide time in milliseconds, 0 to 5000.
    SlideMs(f32),
    /// Arpeggiator settings; fields left out keep their value.
    Arp(ArpSpec),
    /// Children of a layer channel, in order; each must be an existing
    /// channel that is not a layer.
    LayerChildren(#[schemars(with = "Vec<u32>")] Vec<ChannelId>),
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

/// Where an Atlas layer's patch comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AtlasPatchSpec {
    /// A built-in patch: Glass Keys, Soft Pad, Round Bass, Nylon Pluck or
    /// Drawbar Organ.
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
    /// Mixer track index this one outputs to; not itself, and the routing
    /// must not loop. Inserts output to 0 (master) by default.
    RouteTo(#[schemars(with = "u16")] MixerTrackIndex),
    /// Polarity of both sides flipped or not.
    PhaseInverted(bool),
    /// Left and right swapped or not.
    SwapStereo(bool),
    /// Stereo width, -1 (mono) to 1 (side doubled); 0 leaves it unchanged.
    StereoSeparation(f32),
    /// FX master switch: true skips the whole effect chain, keeping each
    /// slot's own enabled state.
    EffectsBypassed(bool),
    /// Armed for recording. Inserts only. Recording audio takes the input
    /// of the first armed insert that has one, and its clip plays through it.
    Armed(bool),
    /// Stereo input pair of the audio input device, 0 (inputs 1 and 2) to
    /// 15, or null for none. Inserts only.
    Input(Option<u8>),
    /// When the input plays live through the track's effects: off, on, or
    /// auto (while armed). Inserts only. Needs an input.
    Monitor(MonitorModeSpec),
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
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
    /// Pattern id, from project_snapshot or the create_pattern result.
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

/// How load_slicer_loop cuts a loop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum SliceSpec {
    /// One slice per detected transient (default).
    #[default]
    Onsets,
    /// Equal parts.
    Grid {
        /// Number of parts, 1 to 64.
        slices: u32,
    },
}
