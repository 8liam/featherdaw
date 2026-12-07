//! Edit and field enums.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::color::Rgb;
use crate::config::labels;
use crate::ids::{
    ChannelId, ClipId, MixerTrackIndex, NoteId, PatternId, PlaylistTrackId, SampleId,
};
use crate::project::{
    Channel, ChannelKind, Clip, Note, PanelLayout, Pattern, PatternLength, PlaylistTrack,
    SampleRef, TrackHeight,
};
use crate::time::{Bpm, TimeSignature};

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
    /// Change one mixer setting.
    SetMixerTrack {
        /// Strip to change.
        index: MixerTrackIndex,
        /// New value.
        field: MixerTrackField,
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
            Self::SetMixerTrack { .. } => labels::SET_MIXER_TRACK,
            Self::SetTempo { .. } => labels::SET_TEMPO,
            Self::SetTimeSignature { .. } => labels::SET_TIME_SIGNATURE,
            Self::AddSample { .. } => labels::ADD_SAMPLE,
            Self::RemoveSample { .. } => labels::REMOVE_SAMPLE,
            Self::SetPanelLayout { .. } => labels::SET_PANEL_LAYOUT,
            Self::Batch { label, .. } => return label.clone(),
        };
        EditLabel(Cow::Borrowed(text))
    }
}
