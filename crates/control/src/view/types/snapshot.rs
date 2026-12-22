//! Project overview and compact snapshot.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex,
    PatternId, PlaylistTrackId, Tick,
};

use crate::command::{ControllerLinkSpec, LfoSpec, MonitorModeSpec, PointSpec};
use crate::model::{
    AutomationTargetSpec, ClipStretchSpec, FadeCurveSpec, MpeModeSpec, PerformanceView,
    StretchModeSpec, TrackModeSpec,
};

/// Song settings and item counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProjectInfo {
    /// Project name.
    pub name: String,
    /// Beats per minute.
    pub tempo_bpm: f64,
    /// Global channel rack swing, 0 (straight) to 1.
    pub swing: f32,
    /// Beats per bar.
    pub numerator: u8,
    /// Beat unit.
    pub denominator: u8,
    /// Ticks per quarter note.
    pub ppq: u32,
    /// Ticks per step (a sixteenth note).
    #[schemars(with = "u64")]
    pub ticks_per_step: Tick,
    /// Ticks per bar at the current time signature.
    #[schemars(with = "u64")]
    pub ticks_per_bar: Tick,
    /// End of the last clip in ticks.
    #[schemars(with = "u64")]
    pub song_length: Tick,
    /// Number of channels.
    pub channels: usize,
    /// Number of patterns.
    pub patterns: usize,
    /// Number of playlist clips.
    pub clips: usize,
    /// Number of automation envelopes.
    pub automation: usize,
    /// MPE input setting.
    pub mpe: MpeView,
}

/// How MIDI input reads MPE controllers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MpeView {
    /// How zones are found.
    pub mode: MpeModeSpec,
    /// Member channels of a manual zone.
    pub members: u8,
    /// Semitones of a full per-note bend.
    pub bend_range: u8,
}

/// A compact project summary meant for a language model to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Snapshot {
    /// Song settings.
    pub info: ProjectInfo,
    /// Channels in rack order.
    pub channels: Vec<ChannelSummary>,
    /// Patterns in selector order.
    pub patterns: Vec<PatternSummary>,
    /// Playlist tracks, top to bottom.
    pub tracks: Vec<TrackSummary>,
    /// Playlist clips by start.
    pub clips: Vec<ClipSummary>,
    /// Master plus every insert that is used or changed from its defaults.
    pub mixer: Vec<MixerSummary>,
    /// Automation envelopes. Values are knob positions from 0 to 1.
    pub automation: Vec<AutomationSummary>,
    /// Playlist time markers by position.
    #[serde(default)]
    pub markers: Vec<MarkerSummary>,
    /// The playlist timeline selection, if any.
    #[serde(default)]
    pub loop_region: Option<LoopRegionView>,
    /// Internal controllers of every kind; left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controllers: Vec<ControllerView>,
    /// Loop recording take groups; left out when there are none. Choose a
    /// take with select_take.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<TakeGroupView>,
    /// Performance mode; left out when nothing in it was ever set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performance: Option<PerformanceView>,
}

/// The passes of one loop recording, one of them active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TakeGroupView {
    /// Take group id, for select_take.
    pub id: u32,
    /// Index of the active take, from 0.
    pub active: u32,
    /// What the takes hold.
    #[serde(flatten)]
    pub source: TakeSourceView,
}

/// What a take group's takes hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TakeSourceView {
    /// Note passes recorded into a pattern.
    Notes {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Notes in each take, in pass order.
        note_counts: Vec<usize>,
    },
    /// Audio passes, one clip each on its own playlist track.
    Audio {
        /// Clip id of each take, in pass order.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
    },
}

/// An internal controller. Outputs and values are knob positions from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ControllerView {
    /// Stable id.
    #[schemars(with = "u32")]
    pub id: ControllerId,
    /// Display name.
    pub name: String,
    /// Kind and its settings.
    #[serde(flatten)]
    pub kind: ControllerKindView,
    /// LFO of a peak or envelope controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lfo: Option<LfoSpec>,
    /// What it drives.
    pub targets: Vec<ControllerLinkSpec>,
}

/// An internal controller's kind and settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ControllerKindView {
    /// Follows a mixer track's level.
    Peak {
        /// Mixer track whose level is followed, after its effects, before its fader.
        #[schemars(with = "u16")]
        source: MixerTrackIndex,
        /// Knob position in silence.
        base: f32,
        /// Depth, -1 to 1; negative values duck.
        volume: f32,
        /// Curve bend, -1 to 1.
        tension: f32,
        /// Follower rise time in milliseconds.
        attack_ms: f32,
        /// Follower fall time in milliseconds.
        release_ms: f32,
    },
    /// A drawn envelope restarted by each note of a channel.
    Envelope {
        /// Channel id whose notes restart it.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// The envelope, times in ticks from the note start.
        points: Vec<PointSpec>,
        /// Point held while the note is held.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sustain: Option<u16>,
    },
    /// Pitch (output 0) and velocity (output 1) of a channel's last note.
    Keyboard {
        /// Channel id it follows.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Key at pitch output 0.
        key_low: u8,
        /// Key at pitch output 1.
        key_high: u8,
    },
    /// An expression of a, b, c, time and beat.
    Formula {
        /// The expression.
        expression: String,
        /// Knob a.
        a: f32,
        /// Knob b.
        b: f32,
        /// Knob c.
        c: f32,
    },
    /// A two-axis pad: X is output 0, Y output 1.
    Xy {
        /// Horizontal position.
        x: f32,
        /// Vertical position.
        y: f32,
    },
}

/// One playlist time marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MarkerSummary {
    /// Marker id.
    #[schemars(with = "u64")]
    pub id: MarkerId,
    /// Position in ticks.
    #[schemars(with = "u64")]
    pub at: Tick,
    /// Display name.
    pub name: String,
    /// What song playback does on reaching it.
    #[serde(default)]
    pub action: crate::model::MarkerActionSpec,
    /// Time signature from here, as "3/4"; none keeps the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// A stretch of song time selected on the playlist ruler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LoopRegionView {
    /// First tick inside.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// First tick after.
    #[schemars(with = "u64")]
    pub end: Tick,
}

/// One channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelSummary {
    /// Channel id.
    #[schemars(with = "u32")]
    pub id: ChannelId,
    /// Display name.
    pub name: String,
    /// What it plays.
    pub source: ChannelSource,
    /// Linear gain.
    pub volume: f32,
    /// -1 to 1.
    pub pan: f32,
    /// Silenced or not.
    pub muted: bool,
    /// Mixer track it feeds.
    #[schemars(with = "u16")]
    pub mixer_track: MixerTrackIndex,
    /// Cut groups, mono, portamento and arpeggiator; left out while every
    /// rule is at its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<crate::model::VoiceView>,
    /// Channel button icon; left out when none is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<crate::model::ChannelIconSpec>,
    /// Mute lock.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute_locked: bool,
    /// Steps it loops over in every pattern; left out when it follows the
    /// pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_steps: Option<u32>,
    /// Rack filter group; left out when unsorted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Loop Slicer: start of each slice in seconds; left out for any other
    /// channel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slices_secs: Vec<f64>,
}

/// What a channel plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChannelSource {
    /// One-shot sampler.
    Sampler {
        /// File name of the sample, if one is loaded.
        sample: Option<String>,
        /// Key that plays it unpitched.
        root_key: u8,
    },
    /// Source of audio clips.
    AudioClip {
        /// File name of the sample.
        sample: Option<String>,
    },
    /// Instrument processor.
    Instrument {
        /// Processor id.
        processor: String,
        /// Atlas: the patch of each layer, null for an empty layer. Prism and
        /// Wavetable: the wavetable file of each oscillator, null for none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        layers: Vec<Option<String>>,
        /// Sandbox setting of a hosted plugin; absent follows the app default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sandbox: Option<bool>,
    },
    /// Layer channel: plays each note on its children.
    Layer {
        /// Child channel ids.
        #[schemars(with = "Vec<u32>")]
        children: Vec<ChannelId>,
    },
}

/// One pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatternSummary {
    /// Pattern id.
    #[schemars(with = "u32")]
    pub id: PatternId,
    /// Display name.
    pub name: String,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// One lane per channel with notes.
    pub lanes: Vec<LaneSummary>,
}

/// The notes of one channel in a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LaneSummary {
    /// Channel id.
    #[schemars(with = "u32")]
    pub channel: ChannelId,
    /// Number of notes.
    pub notes: usize,
    /// Step grid as "x" (on) and "." (off) when every note is a plain step.
    pub steps: Option<String>,
    /// Lowest and highest key.
    pub key_range: Option<(u8, u8)>,
}

/// One playlist track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TrackSummary {
    /// Playlist track id.
    #[schemars(with = "u32")]
    pub id: PlaylistTrackId,
    /// Display name.
    pub name: String,
    /// Silenced or not.
    pub muted: bool,
    /// Track mode.
    #[serde(default)]
    pub mode: TrackModeSpec,
    /// Mute lock.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute_locked: bool,
    /// Header icon, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<crate::model::ChannelIconSpec>,
    /// Grouped with the track above.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grouped: bool,
    /// Number of clips on it.
    pub clips: usize,
}

/// One playlist clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ClipSummary {
    /// Clip id.
    #[schemars(with = "u64")]
    pub id: ClipId,
    /// Playlist track id.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Start in ticks.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// Silenced or not.
    pub muted: bool,
    /// What it plays.
    pub source: ClipSourceView,
    /// Fades, stretch and pitch of an audio clip. Left out for other clips
    /// and for audio clips with every setting at its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioClipView>,
}

/// Fades, time stretch and pitch shift of an audio clip.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AudioClipView {
    /// Fade in length in ticks.
    #[schemars(with = "u64")]
    pub fade_in: Tick,
    /// Fade out length in ticks.
    #[schemars(with = "u64")]
    pub fade_out: Tick,
    /// Fade in shape.
    pub fade_in_curve: FadeCurveSpec,
    /// Fade out shape.
    pub fade_out_curve: FadeCurveSpec,
    /// Pitch shift in cents; 100 is one semitone.
    pub pitch_cents: i16,
    /// Time stretch.
    pub stretch: ClipStretchSpec,
    /// Plays the sample backwards.
    #[serde(default)]
    pub reverse: bool,
    /// The pitch shift also changes the speed.
    #[serde(default)]
    pub varispeed: bool,
    /// Clip gain in dB.
    #[serde(default)]
    pub gain_db: f32,
    /// How the stretch is made.
    #[serde(default)]
    pub stretch_mode: StretchModeSpec,
    /// Tempo the sample was recorded at, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_bpm: Option<f64>,
}

/// What a clip plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipSourceView {
    /// A pattern.
    Pattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Ticks skipped at the pattern start.
        #[schemars(with = "u64")]
        offset: Tick,
    },
    /// An audio clip channel's sample.
    Audio {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Frames skipped at the sample start.
        offset_frames: u64,
    },
    /// An automation envelope.
    Automation {
        /// Automation id.
        #[schemars(with = "u32")]
        automation: AutomationId,
        /// Ticks skipped at the envelope start.
        #[schemars(with = "u64")]
        offset: Tick,
    },
}

/// One mixer track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixerSummary {
    /// Mixer track index, 0 is master.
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
    /// Effects in chain order.
    pub effects: Vec<EffectSummary>,
    /// Post-fader sends as (destination, level).
    #[schemars(with = "Vec<(u16, f32)>")]
    pub sends: Vec<(MixerTrackIndex, f32)>,
    /// Destinations among `sends` that are sidechain sends (FL's "Sidechain
    /// to this track"): they key effects there and carry no audio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<u16>")]
    pub sidechain_sends: Vec<MixerTrackIndex>,
}

/// A mixer track's stereo tools and FX master switch.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixerTrackTools {
    /// Polarity flipped or not.
    pub phase_inverted: bool,
    /// Left and right swapped or not.
    pub swap_stereo: bool,
    /// Stereo width, -1 (mono) to 1 (side doubled).
    pub stereo_separation: f32,
    /// Whether the FX master switch skips the whole effect chain.
    pub effects_bypassed: bool,
    /// Armed for recording.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub armed: bool,
    /// Stereo input pair (0 is inputs 1 and 2), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u8>,
    /// When the input plays through the track: off, on or auto.
    #[serde(default, skip_serializing_if = "is_monitor_off")]
    pub monitor: MonitorModeSpec,
    /// Whether audio takes keep the track's effects (print wet).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub record_wet: bool,
    /// Icon by the name, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<crate::model::ChannelIconSpec>,
}

fn is_monitor_off(mode: &MonitorModeSpec) -> bool {
    *mode == MonitorModeSpec::Off
}

impl From<&studio_core::MixerTrack> for MixerTrackTools {
    fn from(track: &studio_core::MixerTrack) -> Self {
        Self {
            phase_inverted: track.phase_inverted,
            swap_stereo: track.swap_stereo,
            stereo_separation: track.stereo_separation,
            effects_bypassed: track.effects_bypassed,
            armed: track.armed,
            input: track.input,
            monitor: track.monitor.into(),
            record_wet: track.record_wet,
            icon: track.icon.map(|icon| Some(icon).into()),
        }
    }
}

/// One effect slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EffectSummary {
    /// Effect slot id.
    #[schemars(with = "u64")]
    pub slot: EffectSlotId,
    /// Processor id.
    pub processor: String,
    /// Whether it runs.
    pub enabled: bool,
    /// Wet share.
    pub mix: f32,
    /// Name given to the slot, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Sandbox setting of a hosted plugin; absent follows the app default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<bool>,
}

/// One automation envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AutomationSummary {
    /// Automation id.
    #[schemars(with = "u32")]
    pub id: AutomationId,
    /// Display name.
    pub name: String,
    /// What it drives.
    pub target: AutomationTargetSpec,
    /// Number of points.
    pub points: usize,
    /// Time of the last point in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// Owning pattern; none for clip envelopes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u32>")]
    pub pattern: Option<PatternId>,
}
