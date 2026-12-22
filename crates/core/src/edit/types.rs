//! Edit and field enums.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use studio_plugin::{ParamId, ProcessorConfig};

use crate::automation::{Automation, AutomationPoint, AutomationTarget};
use crate::color::Rgb;
use crate::config::labels;
use crate::ids::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex, NoteId,
    PatternId, PlaylistTrackId, SampleId, TakeGroupId,
};
use crate::project::{
    Channel, ChannelIcon, ChannelKind, ChannelVoice, Clip, ControllerLink, EffectSlot,
    LaunchQuantize, LaunchSlot, LoopRegion, MixerSend, MonitorMode, MpeSettings, Note, PanelLayout,
    Pattern, PatternLength, PitchEdit, PlaylistTrack, ProcessorKey, ProjectInfo, SampleRef,
    TakeGroup, TimeMarker, TrackHeight, TrackMode,
};
use crate::time::{Bpm, Tick, TimeSignature};

/// Text shown for an undo step, as in "Undo: <label>".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditLabel(pub Cow<'static, str>);

/// One reversible change to a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    /// Insert a channel at a rack position.
    AddChannel {
        /// The new channel.
        channel: Channel,
        /// Rack position.
        index: usize,
    },
    /// Delete a channel with its notes and audio clips.
    RemoveChannel {
        /// Channel to delete.
        id: ChannelId,
    },
    /// Reorder a channel.
    MoveChannel {
        /// Channel to move.
        id: ChannelId,
        /// New rack position.
        to: usize,
    },
    /// Change one channel setting.
    SetChannel {
        /// Channel to change.
        id: ChannelId,
        /// New value.
        field: ChannelField,
    },
    /// Insert a pattern.
    AddPattern {
        /// The new pattern.
        pattern: Pattern,
        /// Selector position.
        index: usize,
    },
    /// Delete a pattern with its playlist clips.
    RemovePattern {
        /// Pattern to delete.
        id: PatternId,
    },
    /// Reorder a pattern in the selector.
    MovePattern {
        /// Pattern to move.
        id: PatternId,
        /// New selector position.
        to: usize,
    },
    /// Change one pattern setting.
    SetPattern {
        /// Pattern to change.
        id: PatternId,
        /// New value.
        field: PatternField,
    },
    /// Add notes to a lane.
    AddNotes {
        /// Pattern that holds the lane.
        pattern: PatternId,
        /// Channel of the lane.
        channel: ChannelId,
        /// Notes with unused ids.
        notes: Vec<Note>,
    },
    /// Delete notes from a lane.
    RemoveNotes {
        /// Pattern that holds the lane.
        pattern: PatternId,
        /// Channel of the lane.
        channel: ChannelId,
        /// Notes to delete.
        ids: Vec<NoteId>,
    },
    /// Overwrite notes, matched by id.
    ReplaceNotes {
        /// Pattern that holds the lane.
        pattern: PatternId,
        /// Channel of the lane.
        channel: ChannelId,
        /// New note values.
        notes: Vec<Note>,
    },
    /// Insert a playlist track.
    AddPlaylistTrack {
        /// The new track.
        track: PlaylistTrack,
        /// Row position.
        index: usize,
    },
    /// Delete a playlist track with its clips.
    RemovePlaylistTrack {
        /// Track to delete.
        id: PlaylistTrackId,
    },
    /// Change one playlist track setting.
    SetPlaylistTrack {
        /// Track to change.
        id: PlaylistTrackId,
        /// New value.
        field: PlaylistTrackField,
    },
    /// Add clips.
    AddClips {
        /// Clips with unused ids.
        clips: Vec<Clip>,
    },
    /// Delete clips.
    RemoveClips {
        /// Clips to delete.
        ids: Vec<ClipId>,
    },
    /// Overwrite clips, matched by id.
    ReplaceClips {
        /// New clip values.
        clips: Vec<Clip>,
    },
    /// Add a time marker to the playlist.
    AddMarker {
        /// The new marker, with an unused id.
        marker: TimeMarker,
    },
    /// Delete a time marker.
    RemoveMarker {
        /// Marker to delete.
        id: MarkerId,
    },
    /// Change one time marker setting.
    SetMarker {
        /// Marker to change.
        id: MarkerId,
        /// New value.
        field: MarkerField,
    },
    /// Set or clear the playlist timeline selection.
    SetLoopRegion {
        /// New region, or `None` to clear it.
        region: Option<LoopRegion>,
    },
    /// Fill, change or clear one launch slot.
    SetLaunchSlot {
        /// Track column.
        track: PlaylistTrackId,
        /// Scene row.
        scene: u8,
        /// New slot at that cell, or `None` to clear it.
        slot: Option<LaunchSlot>,
    },
    /// Turn performance mode on or off and set its launch grid.
    SetPerformance {
        /// Whether launched clips play instead of the song.
        enabled: bool,
        /// When launches take effect.
        quantize: LaunchQuantize,
    },
    /// Insert an automation envelope.
    AddAutomation {
        /// The new envelope.
        automation: Automation,
        /// List position.
        index: usize,
    },
    /// Delete an automation envelope with its playlist clips.
    RemoveAutomation {
        /// Envelope to delete.
        id: AutomationId,
    },
    /// Change one automation setting.
    SetAutomation {
        /// Envelope to change.
        id: AutomationId,
        /// New value.
        field: AutomationField,
    },
    /// Insert a group of loop recording takes.
    AddTakeGroup {
        /// The new group.
        group: TakeGroup,
        /// List position.
        index: usize,
    },
    /// Delete a take group. Its notes and clips stay as they are.
    RemoveTakeGroup {
        /// Group to delete.
        id: TakeGroupId,
    },
    /// Make another take of a group the active one: its notes replace the
    /// recorded channels' notes in the pattern, or its clip is unmuted and
    /// the others muted. The notes in the pattern go back into the take
    /// that was active.
    SelectTake {
        /// The group.
        group: TakeGroupId,
        /// Take index.
        take: u32,
    },
    /// Change one mixer setting.
    SetMixerTrack {
        /// Strip to change.
        index: MixerTrackIndex,
        /// New value.
        field: MixerTrackField,
    },
    /// Replace a mixer track's post-fader sends. Fails if the result breaks a
    /// routing rule, such as a loop.
    SetMixerSends {
        /// Strip to change.
        index: MixerTrackIndex,
        /// New sends, sorted by destination when applied.
        sends: Vec<MixerSend>,
    },
    /// Insert an internal controller.
    AddController {
        /// The new controller.
        controller: crate::controller::Controller,
        /// List position.
        index: usize,
    },
    /// Delete an internal controller and its links.
    RemoveController {
        /// Controller to delete.
        id: ControllerId,
    },
    /// Change one internal controller setting or its links.
    SetController {
        /// Controller to change.
        id: ControllerId,
        /// New value.
        field: ControllerField,
    },
    /// Insert an effect into a mixer track's chain.
    AddEffect {
        /// Track that gets the effect.
        track: MixerTrackIndex,
        /// The new slot.
        slot: EffectSlot,
        /// Chain position.
        index: usize,
    },
    /// Remove an effect slot.
    RemoveEffect {
        /// Slot to remove.
        id: EffectSlotId,
    },
    /// Reorder an effect within its chain.
    MoveEffect {
        /// Slot to move.
        id: EffectSlotId,
        /// New chain position.
        to: usize,
    },
    /// Change one effect slot setting.
    SetEffect {
        /// Slot to change.
        id: EffectSlotId,
        /// New value.
        field: EffectField,
    },
    /// Set one saved parameter value of a processor. `None` returns it to its default.
    SetProcessorParam {
        /// Instrument channel or effect slot.
        target: ProcessorKey,
        /// Which parameter.
        param: ParamId,
        /// Plain value, or `None` for the default.
        value: Option<f64>,
    },
    /// Replace a processor's kind and saved state.
    SetProcessor {
        /// Instrument channel or effect slot.
        target: ProcessorKey,
        /// New kind and state. While the kind stays the same, the target
        /// keeps its own sandbox setting.
        config: ProcessorConfig,
    },
    /// Choose whether a hosted plugin runs in a helper process. `None`
    /// follows the app's default.
    SetProcessorSandbox {
        /// Instrument channel or effect slot.
        target: ProcessorKey,
        /// New setting.
        sandbox: Option<bool>,
    },
    /// Change the tempo.
    SetTempo {
        /// New tempo.
        tempo: Bpm,
    },
    /// Change the time signature.
    SetTimeSignature {
        /// New signature.
        signature: TimeSignature,
    },
    /// Replace every controller link.
    SetControllerLinks {
        /// New links; no two listen to the same control.
        links: Vec<ControllerLink>,
    },
    /// Change how MIDI input reads MPE controllers.
    SetMpe {
        /// New setting.
        mpe: MpeSettings,
    },
    /// Change the global channel rack swing.
    SetSwing {
        /// New amount, 0.0 to `SWING_MAX`.
        swing: f32,
    },
    /// Change the author and the song details.
    SetProjectInfo {
        /// New author.
        author: String,
        /// New title, genre and notes.
        info: ProjectInfo,
    },
    /// Add a sample to the pool.
    AddSample {
        /// The new reference.
        sample: SampleRef,
    },
    /// Remove a sample from the pool. Channels that use it keep their id.
    RemoveSample {
        /// Sample to remove.
        id: SampleId,
    },
    /// Replace the saved panel geometry.
    SetPanelLayout {
        /// New layout.
        layout: PanelLayout,
    },
    /// Save the pitch editor notes of an audio clip in place of what was
    /// saved before. The clip and samples are not checked: notes that match
    /// nothing are ignored, and dropped when the file is loaded.
    SetPitchEdit {
        /// Clip the notes belong to.
        clip: ClipId,
        /// The notes. `None` forgets them.
        edit: Option<PitchEdit>,
    },
    /// Several edits that undo as one step.
    Batch {
        /// Undo label for the group.
        label: EditLabel,
        /// Applied in order.
        edits: Vec<Edit>,
    },
}

/// A single channel setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChannelField {
    /// Display name.
    Name(String),
    /// Display color.
    Color(Rgb),
    /// Linear gain.
    Volume(f32),
    /// Stereo position.
    Pan(f32),
    /// Mute state.
    Muted(bool),
    /// Mixer routing.
    MixerTrack(MixerTrackIndex),
    /// Sound source.
    Kind(ChannelKind),
    /// Cut groups, mono, portamento and arpeggiator.
    Voice(ChannelVoice),
    /// Channel button icon; `None` shows the kind glyph.
    Icon(Option<ChannelIcon>),
    /// Mute lock.
    MuteLocked(bool),
    /// Loop length in steps; `None` follows the pattern.
    LoopSteps(Option<u32>),
    /// Display filter group; `None` is unsorted.
    Group(Option<String>),
}

/// A single pattern setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PatternField {
    /// Display name.
    Name(String),
    /// Display color.
    Color(Rgb),
    /// Pattern length.
    Length(PatternLength),
}

/// A single playlist track setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlaylistTrackField {
    /// Display name.
    Name(String),
    /// Display color.
    Color(Rgb),
    /// Mute state.
    Muted(bool),
    /// Row height.
    Height(TrackHeight),
    /// Track mode.
    Mode(TrackMode),
    /// Mute lock.
    MuteLocked(bool),
    /// Header icon.
    Icon(Option<ChannelIcon>),
    /// Grouped with the track above.
    Grouped(bool),
}

/// A single time marker setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MarkerField {
    /// Display name.
    Name(String),
    /// Position in the song.
    At(Tick),
    /// What playback does on reaching it.
    Action(crate::MarkerAction),
    /// The time signature from here on, if any.
    Signature(Option<crate::TimeSignature>),
}

/// A single mixer setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MixerTrackField {
    /// Display name.
    Name(String),
    /// Display color.
    Color(Rgb),
    /// Linear gain.
    Volume(f32),
    /// Stereo position.
    Pan(f32),
    /// Mute state.
    Muted(bool),
    /// Solo state.
    Solo(bool),
    /// Output routing.
    RouteTo(MixerTrackIndex),
    /// Polarity flip.
    PhaseInverted(bool),
    /// Left and right swapped.
    SwapStereo(bool),
    /// Stereo image width.
    StereoSeparation(f32),
    /// FX master switch: skip the whole chain.
    EffectsBypassed(bool),
    /// Armed for recording.
    Armed(bool),
    /// Input pair, or none.
    Input(Option<u8>),
    /// When the input is heard.
    Monitor(MonitorMode),
    /// Takes keep the effects.
    RecordWet(bool),
    /// Icon by the name.
    Icon(Option<ChannelIcon>),
}

/// A single automation setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AutomationField {
    /// Display name.
    Name(String),
    /// Display color.
    Color(Rgb),
    /// What the envelope drives.
    Target(AutomationTarget),
    /// Envelope points, sorted by time.
    Points(Vec<AutomationPoint>),
}

/// A single internal controller setting and its value. The peak settings
/// apply to peak controllers only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ControllerField {
    /// Display name.
    Name(String),
    /// Mixer track whose level is followed.
    Source(MixerTrackIndex),
    /// Knob position in silence, 0.0 to 1.0.
    Base(f32),
    /// Depth, -1.0 to 1.0.
    Volume(f32),
    /// Curve bend, -1.0 to 1.0.
    Tension(f32),
    /// Follower rise time in milliseconds.
    AttackMs(f32),
    /// Follower fall time in milliseconds.
    ReleaseMs(f32),
    /// What the controller drives, each target once.
    Targets(Vec<crate::controller::TargetLink>),
    /// The LFO of a peak or envelope controller.
    Lfo(crate::controller::Lfo),
    /// Every setting of the kind, which may change the kind.
    Kind(crate::controller::ControllerKind),
}

/// A single effect slot setting and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectField {
    /// Whether the effect runs.
    Enabled(bool),
    /// Wet share, 0.0 to 1.0.
    Mix(f32),
    /// Display name; `None` shows the processor's name.
    Name(Option<String>),
}

impl Edit {
    /// The undo label: a default per variant, or the batch's own.
    pub fn label(&self) -> EditLabel {
        let text = match self {
            Self::AddChannel { .. } => labels::ADD_CHANNEL,
            Self::RemoveChannel { .. } => labels::REMOVE_CHANNEL,
            Self::MoveChannel { .. } => labels::MOVE_CHANNEL,
            Self::SetChannel { .. } => labels::SET_CHANNEL,
            Self::AddPattern { .. } => labels::ADD_PATTERN,
            Self::RemovePattern { .. } => labels::REMOVE_PATTERN,
            Self::MovePattern { .. } => labels::MOVE_PATTERN,
            Self::SetPattern { .. } => labels::SET_PATTERN,
            Self::AddNotes { .. } => labels::ADD_NOTES,
            Self::RemoveNotes { .. } => labels::REMOVE_NOTES,
            Self::ReplaceNotes { .. } => labels::REPLACE_NOTES,
            Self::AddPlaylistTrack { .. } => labels::ADD_PLAYLIST_TRACK,
            Self::RemovePlaylistTrack { .. } => labels::REMOVE_PLAYLIST_TRACK,
            Self::SetPlaylistTrack { .. } => labels::SET_PLAYLIST_TRACK,
            Self::AddClips { .. } => labels::ADD_CLIPS,
            Self::RemoveClips { .. } => labels::REMOVE_CLIPS,
            Self::ReplaceClips { .. } => labels::REPLACE_CLIPS,
            Self::AddMarker { .. } => labels::ADD_MARKER,
            Self::RemoveMarker { .. } => labels::REMOVE_MARKER,
            Self::SetMarker { .. } => labels::SET_MARKER,
            Self::SetLoopRegion { .. } => labels::SET_LOOP_REGION,
            Self::SetLaunchSlot { .. } => labels::SET_LAUNCH_SLOT,
            Self::SetPerformance { .. } => labels::SET_PERFORMANCE,
            Self::AddAutomation { .. } => labels::ADD_AUTOMATION,
            Self::RemoveAutomation { .. } => labels::REMOVE_AUTOMATION,
            Self::SetAutomation { .. } => labels::SET_AUTOMATION,
            Self::AddTakeGroup { .. } => labels::ADD_TAKE_GROUP,
            Self::RemoveTakeGroup { .. } => labels::REMOVE_TAKE_GROUP,
            Self::SelectTake { .. } => labels::SELECT_TAKE,
            Self::SetMixerTrack { .. } => labels::SET_MIXER_TRACK,
            Self::SetMixerSends { .. } => labels::SET_MIXER_SENDS,
            Self::AddController { .. } => labels::ADD_CONTROLLER,
            Self::RemoveController { .. } => labels::REMOVE_CONTROLLER,
            Self::SetController { .. } => labels::SET_CONTROLLER,
            Self::AddEffect { .. } => labels::ADD_EFFECT,
            Self::RemoveEffect { .. } => labels::REMOVE_EFFECT,
            Self::MoveEffect { .. } => labels::MOVE_EFFECT,
            Self::SetEffect { .. } => labels::SET_EFFECT,
            Self::SetProcessorParam { .. } => labels::SET_PROCESSOR_PARAM,
            Self::SetProcessor { .. } => labels::SET_PROCESSOR,
            Self::SetProcessorSandbox { .. } => labels::SET_PROCESSOR_SANDBOX,
            Self::SetTempo { .. } => labels::SET_TEMPO,
            Self::SetTimeSignature { .. } => labels::SET_TIME_SIGNATURE,
            Self::SetMpe { .. } => labels::SET_MPE,
            Self::SetSwing { .. } => labels::SET_SWING,
            Self::SetControllerLinks { .. } => labels::SET_CONTROLLER_LINKS,
            Self::SetProjectInfo { .. } => labels::SET_PROJECT_INFO,
            Self::AddSample { .. } => labels::ADD_SAMPLE,
            Self::RemoveSample { .. } => labels::REMOVE_SAMPLE,
            Self::SetPanelLayout { .. } => labels::SET_PANEL_LAYOUT,
            Self::SetPitchEdit { .. } => labels::SET_PITCH_EDIT,
            Self::Batch { label, .. } => return label.clone(),
        };
        EditLabel(Cow::Borrowed(text))
    }
}
