//! Project model types.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use studio_plugin::ProcessorConfig;
use studio_plugin::chain::NodeId;

use crate::audio_clip::AudioClipParams;
use crate::automation::Automation;
use crate::color::Rgb;
use crate::ids::{
    AutomationId, ChannelId, ClipId, EffectSlotId, MarkerId, MixerTrackIndex, NoteId, PatternId,
    PlaylistTrackId, SampleId,
};
use crate::time::{Bpm, Tick, TimeSignature};

/// Everything that is saved in a project file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Version of the file layout.
    pub format_version: u32,
    /// Name, author and creation time.
    pub meta: ProjectMeta,
    /// Song tempo.
    pub tempo: Bpm,
    /// Song time signature.
    pub time_signature: TimeSignature,
    /// Global channel rack swing, 0.0 (straight) to `SWING_MAX`. Older files
    /// have none and play straight; straight projects leave it out.
    #[serde(default, skip_serializing_if = "is_straight")]
    pub swing: f32,
    /// How MIDI input reads MPE controllers. Older files have none and
    /// follow what the controller announces.
    #[serde(default, skip_serializing_if = "super::MpeSettings::is_default")]
    pub mpe: super::MpeSettings,
    /// Channels in channel rack order.
    pub channels: Vec<Channel>,
    /// Patterns in selector order.
    pub patterns: Vec<Pattern>,
    /// The song arrangement.
    pub playlist: Playlist,
    /// Automation envelopes, placed in the playlist through clips.
    #[serde(default)]
    pub automation: Vec<Automation>,
    /// Mixer tracks.
    pub mixer: Mixer,
    /// Internal controllers: peak, envelope, keyboard, formula and X-Y.
    /// Older files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controllers: Vec<crate::controller::Controller>,
    /// Sample pool (paths, not audio), sorted by id.
    pub samples: Vec<SampleRef>,
    /// Floating panel geometry.
    pub panels: super::panels::PanelLayout,
    /// Hardware controls linked to project values, FL's per-project links.
    /// Older files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controller_links: Vec<super::link::ControllerLink>,
    /// Loop recording takes. Older files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<super::takes::TakeGroup>,
    /// Performance mode and its launch slots. Older files have none.
    #[serde(default, skip_serializing_if = "super::Performance::is_default")]
    pub performance: super::Performance,
    /// Pitch editor notes of audio clips, sorted by clip. Older files have
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch_edits: Vec<super::pitch::PitchEdit>,
    pub(super) next_id: u64,
}

/// Descriptive data about a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMeta {
    /// Project name.
    pub name: String,
    /// Author name.
    pub author: String,
    /// Creation time in seconds since the Unix epoch.
    pub created_unix_secs: u64,
    /// Title, genre and notes from the project info settings. Older files
    /// have none.
    #[serde(default, skip_serializing_if = "ProjectInfo::is_empty")]
    pub info: ProjectInfo,
}

/// Song details the user types in the project info settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// Song title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Genre.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub genre: String,
    /// Free text notes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// Whether `swing` is exactly zero, so files of straight projects keep
/// their old layout.
fn is_straight(swing: &f32) -> bool {
    swing.to_bits() == 0
}

impl ProjectInfo {
    /// Whether every field is empty.
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.genre.is_empty() && self.text.is_empty()
    }
}

/// A sound source in the channel rack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    /// Stable id.
    pub id: ChannelId,
    /// Display name.
    pub name: String,
    /// Display color.
    pub color: Rgb,
    /// What the channel plays.
    pub kind: ChannelKind,
    /// Linear gain, 0.0 to `CHANNEL_VOLUME_MAX`.
    pub volume: f32,
    /// Stereo position, -1.0 to 1.0.
    pub pan: f32,
    /// Whether the channel is silenced.
    pub muted: bool,
    /// Mixer track the channel feeds.
    pub mixer_track: MixerTrackIndex,
    /// Cut groups, mono, portamento and arpeggiator. Older files have none.
    #[serde(default, skip_serializing_if = "super::ChannelVoice::is_default")]
    pub voice: super::ChannelVoice,
    /// Icon drawn on the channel button, FL's "Change icon". Older files have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<ChannelIcon>,
    /// FL's mute lock (Shift+click the mute LED): solos leave it alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute_locked: bool,
    /// Steps the channel loops over in every pattern, so lanes of different
    /// lengths play against each other (polyrhythm). `None` follows the
    /// pattern length. Older files have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_steps: Option<u32>,
    /// Display filter group (FL's channel rack filter groups). `None` is
    /// unsorted. Older files have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// A channel button icon, picked from the channel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelIcon {
    /// Keyboard instrument.
    Keys,
    /// Sample or loop.
    Sample,
    /// Drums and percussion.
    Drums,
    /// Synthesizer or plugin.
    Synth,
    /// Vocal or recorded audio.
    Voice,
    /// Effect or sound design.
    Fx,
    /// Pattern or step part.
    Steps,
    /// A favourite.
    Star,
}

impl ChannelIcon {
    /// Every icon, in menu order.
    pub const ALL: [Self; 8] = [
        Self::Keys,
        Self::Sample,
        Self::Drums,
        Self::Synth,
        Self::Voice,
        Self::Fx,
        Self::Steps,
        Self::Star,
    ];
}

/// What a channel plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChannelKind {
    /// One-shot sampler.
    Sampler {
        /// Loaded sample, if any.
        sample: Option<SampleId>,
        /// MIDI key that plays the sample unpitched.
        root_key: u8,
    },
    /// Source of audio clips in the playlist.
    AudioClip {
        /// The audio shown and played by its clips.
        sample: SampleId,
    },
    /// A processor that plays the channel's notes, such as a synth or a
    /// hosted plugin.
    Instrument {
        /// Processor kind and saved state.
        processor: ProcessorConfig,
    },
    /// FL's Layer channel: plays each note on its child channels and makes
    /// no sound of its own.
    Layer {
        /// Channels that play the notes, in rack order. Ids of deleted
        /// channels stay saved and play nothing.
        children: Vec<ChannelId>,
    },
}

/// Notes for several channels that loop or get arranged together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    /// Stable id.
    pub id: PatternId,
    /// Display name.
    pub name: String,
    /// Display color.
    pub color: Rgb,
    /// How long the pattern is.
    pub length: PatternLength,
    /// One lane per channel that has notes, sorted by channel id.
    pub lanes: Vec<PatternLane>,
}

/// How long a pattern is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternLength {
    /// Taken from the content.
    #[default]
    Auto,
    /// A fixed number of steps.
    Steps(u32),
}

/// The notes of one channel within a pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternLane {
    /// Channel that plays the notes.
    pub channel: ChannelId,
    /// Sorted by start, then id.
    pub notes: Vec<Note>,
}

/// One note. A step in the step sequencer is a note one step long.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Stable id.
    pub id: NoteId,
    /// Position inside the pattern.
    pub start: Tick,
    /// Duration.
    pub length: Tick,
    /// MIDI key.
    pub key: u8,
    /// 0.0 to 1.0.
    pub velocity: f32,
    /// -1.0 to 1.0.
    pub pan: f32,
    /// Whether the note is silenced.
    pub muted: bool,
    /// Per-note expression beyond velocity and pan.
    #[serde(default, skip_serializing_if = "NoteExpression::is_default")]
    pub expr: NoteExpression,
}

/// How a note glides in pitch, FL's Slide and Porta note flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Glide {
    /// A plain note.
    #[default]
    Off,
    /// Bends the notes already sounding on the channel to this key instead of
    /// starting a voice.
    Slide,
    /// Starts a voice that glides from the previous note's key.
    Portamento,
}

/// One of the sixteen note color groups, 0 to 15.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteColor(pub u8);

impl NoteColor {
    /// The group index wrapped into range.
    pub fn new(index: u8) -> Self {
        Self(index % crate::config::NOTE_COLOR_GROUPS)
    }
}

/// Note properties past velocity and pan, as in FL's Note Properties dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteExpression {
    /// Note-off velocity, 0.0 to 1.0.
    pub release: f32,
    /// Modulation X (FL: filter cutoff), 0.0 to 1.0.
    pub mod_x: f32,
    /// Modulation Y (FL: filter resonance), 0.0 to 1.0.
    pub mod_y: f32,
    /// Slide or portamento.
    pub glide: Glide,
    /// Color group.
    pub color: NoteColor,
    /// Detune in cents, -`NOTE_FINE_PITCH_MAX` to `NOTE_FINE_PITCH_MAX`
    /// (FL's note fine pitch). Older files have none.
    pub fine_pitch: f32,
    /// Note group (FL's Shift+G): clicking one note of a group selects
    /// them all. `None` for an ungrouped note. Older files have none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// Accent (a 303-style step accent): the note plays
    /// `ACCENT_VELOCITY_BOOST` louder. Older files have none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub accent: bool,
    /// Bend, pressure and timbre over the note, shared between copies of
    /// it. Older files have none.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "super::curve::serialize",
        deserialize_with = "super::curve::deserialize"
    )]
    pub curves: Option<std::sync::Arc<super::NoteCurves>>,
}

impl Default for NoteExpression {
    fn default() -> Self {
        Self {
            release: crate::config::DEFAULT_NOTE_RELEASE,
            mod_x: crate::config::DEFAULT_NOTE_MOD,
            mod_y: crate::config::DEFAULT_NOTE_MOD,
            glide: Glide::Off,
            color: NoteColor::default(),
            fine_pitch: crate::config::DEFAULT_NOTE_FINE_PITCH,
            group: None,
            accent: false,
            curves: None,
        }
    }
}

impl NoteExpression {
    /// Whether every field holds its default, so files can leave it out.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The song arrangement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    /// Tracks from top to bottom.
    pub tracks: Vec<PlaylistTrack>,
    /// Sorted by start, then id.
    pub clips: Vec<Clip>,
    /// Named points on the timeline, sorted by position, then id. Older
    /// files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<TimeMarker>,
    /// The timeline selection made on the ruler, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_region: Option<LoopRegion>,
}

/// A named point on the playlist timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeMarker {
    /// Stable id.
    pub id: MarkerId,
    /// Position in the song.
    pub at: Tick,
    /// Display name.
    pub name: String,
    /// What song playback does on reaching it. Older files have none.
    #[serde(default, skip_serializing_if = "MarkerAction::is_none")]
    pub action: MarkerAction,
    /// The time signature the playlist grid and bar numbers follow from
    /// here, FL's time signature marker; none keeps the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<TimeSignature>,
}

/// What a time marker does when song playback reaches it, as FL's marker
/// menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerAction {
    /// Nothing; the marker only names a point.
    #[default]
    None,
    /// Jump to the next marker.
    Skip,
    /// Stop playback at the marker, keeping the playhead there.
    Pause,
}

impl MarkerAction {
    /// Whether the marker does nothing, so files can leave it out.
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// A stretch of song time selected on the playlist ruler. `end` is after
/// `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopRegion {
    /// First tick inside the region.
    pub start: Tick,
    /// First tick after the region.
    pub end: Tick,
}

impl LoopRegion {
    /// The region between two ticks in either order. `None` when they are
    /// equal.
    pub fn between(a: Tick, b: Tick) -> Option<Self> {
        (a != b).then(|| Self {
            start: a.min(b),
            end: a.max(b),
        })
    }

    /// Ticks covered.
    pub fn length(self) -> Tick {
        self.end.saturating_sub(self.start)
    }
}

/// What a playlist track is set up for, from FL Studio's Track Mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackMode {
    /// Any clip type.
    #[default]
    Normal,
    /// Audio recording and audio clips.
    Audio,
    /// An instrument played from this track.
    Instrument,
}

impl TrackMode {
    /// Whether this is the default mode, which is not saved.
    pub fn is_normal(&self) -> bool {
        *self == Self::Normal
    }
}

/// A row in the playlist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistTrack {
    /// Stable id.
    pub id: PlaylistTrackId,
    /// Display name.
    pub name: String,
    /// Display color.
    pub color: Rgb,
    /// Whether the track's clips are silenced.
    pub muted: bool,
    /// Row height.
    pub height: TrackHeight,
    /// Track mode. Older files have none.
    #[serde(default, skip_serializing_if = "TrackMode::is_normal")]
    pub mode: TrackMode,
    /// FL's mute lock (Shift+click the mute switch): clicks and solos leave
    /// the mute state alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute_locked: bool,
    /// Header icon, from the channel icon set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<ChannelIcon>,
    /// FL's "Group with above track": a sub-track of the nearest track
    /// above that is not grouped. Alt+click mutes and solos the group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grouped: bool,
}

/// Playlist row height. Pixel values live in the UI theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackHeight {
    /// Compact row.
    Small,
    /// Default row.
    #[default]
    Normal,
    /// Tall row.
    Large,
}

/// A block placed on a playlist track.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    /// Stable id.
    pub id: ClipId,
    /// Row the clip sits on.
    pub track: PlaylistTrackId,
    /// Position in the song.
    pub start: Tick,
    /// Duration.
    pub length: Tick,
    /// What the clip plays.
    pub source: ClipSource,
    /// Whether the clip is silenced.
    pub muted: bool,
}

/// What a clip plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipSource {
    /// A window into a pattern.
    Pattern {
        /// Source pattern.
        pattern: PatternId,
        /// Ticks skipped at the start of the pattern.
        offset: Tick,
    },
    /// A window into an audio channel's sample.
    Audio {
        /// Audio clip channel.
        channel: ChannelId,
        /// Frames skipped at the start of the sample.
        offset_frames: u64,
        /// Fades, stretch and pitch.
        #[serde(default, skip_serializing_if = "AudioClipParams::is_default")]
        audio: AudioClipParams,
    },
    /// A window into an automation envelope.
    Automation {
        /// Source envelope.
        automation: AutomationId,
        /// Ticks skipped at the start of the envelope.
        offset: Tick,
    },
}

/// The mixer. Index 0 is master.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mixer {
    /// Master followed by the inserts.
    pub tracks: Vec<MixerTrack>,
}

/// One mixer strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MixerTrack {
    /// Display name.
    pub name: String,
    /// Display color.
    pub color: Rgb,
    /// Linear gain.
    pub volume: f32,
    /// -1.0 to 1.0.
    pub pan: f32,
    /// Whether the track is silenced.
    pub muted: bool,
    /// Whether the track is soloed.
    pub solo: bool,
    /// Track this one sends its output to.
    pub route_to: MixerTrackIndex,
    /// Effect chain, processed in order before the fader.
    #[serde(default)]
    pub effects: Vec<EffectSlot>,
    /// Extra post-fader outputs, sorted by destination, one per destination.
    #[serde(default)]
    pub sends: Vec<MixerSend>,
    /// Whether the polarity of both sides is flipped, before the fader.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub phase_inverted: bool,
    /// Whether the left and right sides trade places, before the fader.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_stereo: bool,
    /// Width of the stereo image, `STEREO_SEPARATION_MIN` (mono) to
    /// `STEREO_SEPARATION_MAX` (side doubled); 0.0 leaves it unchanged.
    #[serde(default, skip_serializing_if = "is_neutral_separation")]
    pub stereo_separation: f32,
    /// FX master switch: when set, the whole effect chain is skipped while
    /// each slot keeps its own enabled state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub effects_bypassed: bool,
    /// Whether the track is armed for recording.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub armed: bool,
    /// Stereo input pair of the audio input device the track records and
    /// monitors (0 is inputs 1 and 2), or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u8>,
    /// When the track's input is heard through its effects.
    #[serde(default, skip_serializing_if = "MonitorMode::is_off")]
    pub monitor: MonitorMode,
    /// Whether an audio take keeps the track's effects ("print wet"),
    /// instead of the dry input. Needs the input monitored.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub record_wet: bool,
    /// Icon by the name, from the channel icon set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<ChannelIcon>,
}

/// When a mixer track plays its live input through its effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorMode {
    /// Never.
    #[default]
    Off,
    /// Always.
    On,
    /// While the track is armed.
    Auto,
}

impl MonitorMode {
    /// Whether this is `Off`, so saving can omit it.
    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }
}

impl Mixer {
    /// The inserts that play their live input now, packed at the front.
    /// Master never monitors.
    pub fn monitor_routes(&self) -> crate::audio::MonitorRoutes {
        let mut routes = [None; crate::config::MAX_MONITOR_ROUTES];
        let monitored = self
            .tracks
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, track)| track.monitoring())
            .filter_map(|(index, track)| {
                Some(crate::audio::MonitorRoute {
                    track: u16::try_from(index).ok()?,
                    pair: track.input?,
                })
            });
        for (slot, route) in routes.iter_mut().zip(monitored) {
            *slot = Some(route);
        }
        routes
    }
}

impl MixerTrack {
    /// Whether the track plays its input now: it has an input, and
    /// monitoring is on, or automatic while the track is armed.
    pub fn monitoring(&self) -> bool {
        self.input.is_some()
            && match self.monitor {
                MonitorMode::Off => false,
                MonitorMode::On => true,
                MonitorMode::Auto => self.armed,
            }
    }
}

/// Whether `separation` leaves the image unchanged, so saving can omit it.
fn is_neutral_separation(separation: &f32) -> bool {
    *separation == crate::config::DEFAULT_STEREO_SEPARATION
}

/// A post-fader copy of a mixer track's output into another track.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MixerSend {
    /// Track that receives the copy.
    pub to: MixerTrackIndex,
    /// Linear gain of the copy, 0.0 to `MIXER_SEND_LEVEL_MAX`.
    pub level: f32,
    /// FL's "Sidechain to this track": the copy feeds the sidechain input of
    /// the receiving track's effects instead of its audio. Older files have
    /// none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sidechain: bool,
}

impl MixerSend {
    /// An audio send.
    pub fn audio(to: MixerTrackIndex, level: f32) -> Self {
        Self {
            to,
            level,
            sidechain: false,
        }
    }
}

/// One effect in a mixer track's chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectSlot {
    /// Stable id.
    pub id: EffectSlotId,
    /// Processor kind and saved state.
    pub processor: ProcessorConfig,
    /// Whether the effect runs. A disabled effect passes audio unchanged.
    pub enabled: bool,
    /// Wet share, 0.0 (dry) to 1.0 (wet).
    pub mix: f32,
    /// Name shown in the slot instead of the processor's, if set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// The project item that owns a processor instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ProcessorKey {
    /// An instrument channel.
    Channel(ChannelId),
    /// An effect slot.
    Effect(EffectSlotId),
    /// A plugin inside the chain an instrument channel plays.
    ChannelNode {
        /// The channel.
        channel: ChannelId,
        /// The plugin's node.
        node: NodeId,
    },
    /// A plugin inside the chain in an effect slot.
    EffectNode {
        /// The slot.
        slot: EffectSlotId,
        /// The plugin's node.
        node: NodeId,
    },
}

/// A sample used by the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleRef {
    /// Stable id.
    pub id: SampleId,
    /// Absolute path.
    pub path: PathBuf,
    /// Path relative to the project file's folder.
    pub relative_path: Option<PathBuf>,
}

/// A window area whose geometry is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelKind {
    /// Song arrangement.
    Playlist,
    /// Channel rack and step sequencer.
    ChannelRack,
    /// Note editor.
    PianoRoll,
    /// Mixer.
    Mixer,
    /// Sample browser.
    Browser,
    /// Destructive editor for one audio file.
    AudioEditor,
    /// Launch grid of performance mode.
    Performance,
    /// Note-by-note pitch editor for one voice.
    PitchEditor,
}

/// Position, size and visibility of one panel, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PanelGeometry {
    /// Which panel.
    pub kind: PanelKind,
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
    /// Whether the panel is shown.
    pub visible: bool,
}
