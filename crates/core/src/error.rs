//! Error types of the core crate.

use crate::ids::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex, NoteId,
    PatternId, PlaylistTrackId, SampleId, TakeGroupId,
};
use crate::project::ProcessorKey;

/// Why an edit could not be applied. The project is unchanged when one is returned.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// No channel has this id.
    #[error("channel {0:?} not found")]
    ChannelNotFound(ChannelId),
    /// No pattern has this id.
    #[error("pattern {0:?} not found")]
    PatternNotFound(PatternId),
    /// The channel is not played by the named instrument.
    #[error("channel {0:?} is not played by the {1} instrument")]
    WrongInstrument(ChannelId, &'static str),
    /// The Loop Slicer has no loop loaded.
    #[error("the loop slicer on channel {0:?} has no loop loaded")]
    NoSlices(ChannelId),
    /// A Drum Pads pad or layer index is out of range.
    #[error(transparent)]
    Pad(#[from] studio_plugin::builtin::PadError),
    /// No playlist track has this id.
    #[error("playlist track {0:?} not found")]
    TrackNotFound(PlaylistTrackId),
    /// No clip has this id.
    #[error("clip {0:?} not found")]
    ClipNotFound(ClipId),
    /// The clip is a pattern or automation clip.
    #[error("clip {0:?} is not an audio clip")]
    NotAudioClip(ClipId),
    /// Notes heard in a clip that plays backwards have no place in it.
    #[error("clip {0:?} plays its audio in reverse; turn reverse off first")]
    ReversedClip(ClipId),
    /// An audio clip channel plays no notes.
    #[error("channel {0:?} is an audio clip and has no piano roll")]
    NoPianoRoll(ChannelId),
    /// The lane holds no note with this id.
    #[error("note {0:?} not found")]
    NoteNotFound(NoteId),
    /// No automation envelope has this id.
    #[error("automation {0:?} not found")]
    AutomationNotFound(AutomationId),
    /// No internal controller has this id.
    #[error("controller {0:?} not found")]
    ControllerNotFound(ControllerId),
    /// A controller setting is out of range, not a number or does not
    /// apply to the controller's kind.
    #[error("invalid controller setting")]
    InvalidController,
    /// No time marker has this id.
    #[error("marker {0:?} not found")]
    MarkerNotFound(MarkerId),
    /// A loop region ends at or before its start.
    #[error("the time selection must end after it starts")]
    EmptyLoopRegion,
    /// The project holds no sample with this id.
    #[error("sample {0:?} not found")]
    SampleNotFound(SampleId),
    /// No effect slot has this id.
    #[error("effect slot {0:?} not found")]
    EffectNotFound(EffectSlotId),
    /// The channel or slot has no processor, for example a sampler channel.
    #[error("{0:?} has no processor")]
    NoProcessor(ProcessorKey),
    /// Adding would create a second item with this id.
    #[error("id {0} is already in use")]
    DuplicateId(u64),
    /// The mixer has no track at this index.
    #[error("mixer track {} is out of range", .0.0)]
    MixerTrackOutOfRange(MixerTrackIndex),
    /// A send leaves master, targets its own track, repeats a destination,
    /// or has a level out of range.
    #[error("invalid send on mixer track {}", .0.0)]
    InvalidSend(MixerTrackIndex),
    /// The routing would feed a track's output back into itself.
    #[error("mixer routing would loop through track {}", .0.0)]
    MixerCycle(MixerTrackIndex),
    /// The time signature fails `TimeSignature::is_valid`.
    #[error("invalid time signature")]
    InvalidTimeSignature,
    /// A controller link has a controller number above 127, a MIDI channel
    /// above 15, or listens to the same control as another link.
    #[error("invalid controller link")]
    InvalidControllerLink,
    /// The swing amount is not between 0 and `SWING_MAX`.
    #[error("invalid swing amount")]
    InvalidSwing,
    /// The MPE member count or bend range is out of range.
    #[error("invalid MPE setting")]
    InvalidMpe,
    /// No mixer insert is free to take a channel.
    #[error("there are too few free mixer tracks")]
    NoFreeMixerTrack,
    /// The insert position is past the end of the list.
    #[error("index {0} is out of range")]
    IndexOutOfRange(usize),
    /// No take group has this id.
    #[error("take group {id} not found", id = .0.0)]
    TakeGroupNotFound(TakeGroupId),
    /// The take group has no take at this index.
    #[error("take {take} of group {id} not found", take = .1, id = .0.0)]
    TakeNotFound(TakeGroupId, u32),
    /// A fixed limit such as the channel count would be exceeded.
    #[error("limit reached")]
    LimitReached,
}

/// Why a command could not be sent to the audio thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EngineSendError {
    /// The command ring is full.
    #[error("the engine command queue is full")]
    QueueFull,
}
