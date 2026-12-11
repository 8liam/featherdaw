//! The `Command` enum: every project mutation a client can ask for.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    AutomationId, ChannelId, ClipId, EffectSlotId, MixerTrackIndex, PatternId, PlaylistTrackId,
    Rgb, Tick,
};

use super::fields::*;
use crate::model::{AutomationTargetSpec, ProcessorOwner};

/// One project mutation. Each command is one undo step in the app.
///
/// Times are ticks at 96 per quarter note (24 per step). Mixer track 0 is
/// master. Volumes are linear gain, pans run from -1 (left) to 1 (right).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Set the song tempo.
    SetTempo {
        /// Beats per minute, 10 to 522.
        bpm: f64,
    },
    /// Set the song time signature.
    SetTimeSignature {
        /// Beats per bar, 1 to 32.
        numerator: u8,
        /// Beat unit, a power of two up to 32.
        denominator: u8,
    },
    /// Add a sampler channel that plays an audio file from the library.
    AddSamplerChannel {
        /// Channel name; defaults to the file name.
        #[serde(default)]
        name: Option<String>,
        /// Absolute path to the audio file.
        sample: PathBuf,
        /// Mixer insert the channel feeds; defaults to master.
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
        /// MIDI key that plays the sample unpitched; defaults to 60.
        #[serde(default)]
        root_key: Option<u8>,
    },
    /// Add a channel played by an instrument processor.
    AddInstrumentChannel {
        /// Channel name; defaults to the processor id.
        #[serde(default)]
        name: Option<String>,
        /// Processor id from the processor catalog.
        processor: String,
        /// Mixer insert the channel feeds; defaults to master.
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
    },
    /// Change one channel setting.
    SetChannel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Setting and value.
        setting: ChannelSetting,
    },
    /// Delete a channel with its notes and audio clips.
    DeleteChannel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Create an empty pattern, at the end of the pattern list unless
    /// `index` says otherwise.
    CreatePattern {
        /// Pattern name; defaults to "Pattern <n>".
        #[serde(default)]
        name: Option<String>,
        /// Color as #rrggbb.
        #[serde(default)]
        #[schemars(with = "Option<String>")]
        color: Option<Rgb>,
        /// Fixed length in steps; omitted means taken from the notes.
        #[serde(default)]
        length_steps: Option<u32>,
        /// Selector position, 0 is first; defaults to the end. Patterns at and
        /// after it move down one place.
        #[serde(default)]
        index: Option<usize>,
    },
    /// Move a pattern to another selector position.
    MovePattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// New selector position, 0 is first.
        to: usize,
    },
    /// Change one pattern setting.
    SetPattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Setting and value.
        setting: PatternSetting,
    },
    /// Delete a pattern with its playlist clips.
    DeletePattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// Turn step sequencer steps on or off for one channel, from step 0.
    /// A step is a one-step note at the channel's root key.
    SetSteps {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// One entry per step; steps past the end are left alone.
        steps: Vec<bool>,
        /// Velocity of new steps, 0 to 1.
        #[serde(default)]
        velocity: Option<f32>,
    },
    /// Write piano roll notes for one channel in a pattern.
    WriteNotes {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Notes to write.
        notes: Vec<NoteSpec>,
        /// Add to the lane or replace it.
        #[serde(default)]
        mode: WriteMode,
    },
    /// Delete notes of one channel in a pattern.
    ClearNotes {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Which notes; defaults to all.
        #[serde(default)]
        selection: NoteSelection,
    },
    /// Add a playlist track at the bottom.
    AddPlaylistTrack {
        /// Track name; defaults to "Track <n>".
        #[serde(default)]
        name: Option<String>,
    },
    /// Change one playlist track setting.
    SetPlaylistTrack {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Setting and value.
        setting: PlaylistTrackSetting,
    },
    /// Place pattern clips in the playlist.
    PlacePatternClips {
        /// Clips to place.
        clips: Vec<PatternClipSpec>,
    },
    /// Place an audio file in the playlist as an audio clip.
    PlaceAudioClip {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Absolute path to the audio file.
        sample: PathBuf,
        /// Start in ticks.
        #[schemars(with = "u64")]
        start: Tick,
        /// Length in ticks; defaults to the whole file at the current tempo.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
        /// Mixer insert of the clip's channel; defaults to master.
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
    },
    /// Move clips in time or to other tracks.
    MoveClips {
        /// One entry per clip.
        moves: Vec<ClipMove>,
    },
    /// Delete clips.
    DeleteClips {
        /// Clip ids.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
    },
    /// Change one mixer track setting.
    SetMixerTrack {
        /// Mixer track index, 0 is master.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Setting and value.
        setting: MixerSetting,
    },
    /// Set a post-fader send from one mixer track to another. Level 0 removes it.
    SetMixerSend {
        /// Source mixer track, not master.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Destination mixer track.
        #[schemars(with = "u16")]
        to: MixerTrackIndex,
        /// Linear gain, 0 to 2.
        level: f32,
    },
    /// Add an effect to a mixer track's chain.
    AddEffect {
        /// Mixer track index.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Processor id from the processor catalog.
        processor: String,
        /// Chain position; defaults to the end.
        #[serde(default)]
        index: Option<usize>,
    },
    /// Remove an effect slot.
    RemoveEffect {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// Move an effect slot to another position in its chain.
    MoveEffect {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// New chain position, 0 is first.
        index: usize,
    },
    /// Swap the processor of an effect slot, keeping its position, mix and
    /// enabled state. The new processor starts from its defaults.
    ReplaceEffect {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Processor id from the processor catalog.
        processor: String,
    },
    /// Unmute every mixer track and end every solo.
    UnmuteAllMixerTracks,
    /// Change one effect slot setting.
    SetEffect {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Setting and value.
        setting: EffectSetting,
    },
    /// Set a processor parameter, in the parameter's plain units.
    SetProcessorParam {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Parameter id from the processor's parameter list.
        param: u32,
        /// Plain value; omitted returns it to the default.
        #[serde(default)]
        value: Option<f64>,
    },
    /// Create an automation envelope, optionally placed as a playlist clip.
    CreateAutomation {
        /// Envelope name; defaults to "Automation".
        #[serde(default)]
        name: Option<String>,
        /// What it drives.
        target: AutomationTargetSpec,
        /// At least two points; the clip ends at the last one.
        points: Vec<PointSpec>,
        /// Where to place its clip; omitted creates no clip.
        #[serde(default)]
        place: Option<ClipPlacement>,
    },
    /// Replace the points of an automation envelope.
    SetAutomationPoints {
        /// Automation id.
        #[schemars(with = "u32")]
        automation: AutomationId,
        /// At least two points.
        points: Vec<PointSpec>,
    },
    /// Delete an automation envelope with its clips.
    DeleteAutomation {
        /// Automation id.
        #[schemars(with = "u32")]
        automation: AutomationId,
    },
}
