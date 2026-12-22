//! The `Command` enum: every project mutation a client can ask for.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex,
    PatternId, PlaylistTrackId, Rgb, Tick,
};

use super::chain::ChainOp;
use super::fields::*;
use super::note_tools::{NoteFilterSpec, NoteTool};
use crate::model::{
    AutomationTargetSpec, ChopGridSpec, ClipStretchSpec, EncoderModeSpec, FadeCurveSpec,
    LaunchContentSpec, LaunchModeSpec, LaunchQuantizeSpec, LinkCurveSpec, LinkSourceSpec,
    LinkTargetSpec, MarkerActionSpec, MpeModeSpec, ProcessorOwner, SampleTargetSpec,
    StretchModeSpec,
};
use crate::view::ClipSourceView;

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
        /// Absolute path to an audio file inside a library folder, from
        /// search_samples or browse_library.
        sample: PathBuf,
        /// Mixer track index the channel feeds (0 is master, inserts 1 to 32); defaults to 0.
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
        /// MIDI key, 0 to 127, that plays the sample unpitched; defaults to 60 (middle C).
        #[serde(default)]
        root_key: Option<u8>,
    },
    /// Add a channel played by an instrument processor.
    AddInstrumentChannel {
        /// Channel name; defaults to the processor id.
        #[serde(default)]
        name: Option<String>,
        /// Instrument processor id from list_processors with kind instrument.
        processor: String,
        /// Mixer track index the channel feeds (0 is master, inserts 1 to 32); defaults to 0.
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
        /// Preset for the same processor: a factory preset id from
        /// list_presets, or the same object load_preset takes. The channel
        /// starts with its sound instead of default parameters.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preset: Option<PresetSpec>,
    },
    /// Add a layer channel: it plays each note on its children and makes no
    /// sound of its own (FL's Layer channel).
    AddLayerChannel {
        /// Channel name; defaults to "Layer".
        #[serde(default)]
        name: Option<String>,
        /// Child channel ids, in order; none may be a layer.
        #[serde(default)]
        #[schemars(with = "Vec<u32>")]
        children: Vec<ChannelId>,
    },
    /// Change one channel setting.
    SetChannel {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Setting and value.
        setting: ChannelSetting,
    },
    /// Delete a channel with its notes and audio clips.
    DeleteChannel {
        /// Channel id, from project_snapshot or the add_*_channel result.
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
        /// Fixed length in steps of 24 ticks (16 per 4/4 bar); omitted means
        /// the length follows the notes.
        #[serde(default)]
        length_steps: Option<u32>,
        /// Selector position, 0 is first; defaults to the end. Patterns at and
        /// after it move down one place.
        #[serde(default)]
        index: Option<usize>,
    },
    /// Move a pattern to another selector position.
    MovePattern {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// New selector position, 0 is first.
        to: usize,
    },
    /// Change one pattern setting.
    SetPattern {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Setting and value.
        setting: PatternSetting,
    },
    /// Move every note of a pattern (FL's picker Transpose).
    TransposePattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Semitones, negative for down.
        semitones: i8,
    },
    /// Delete a pattern with its playlist clips.
    DeletePattern {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// Turn step sequencer steps on or off for one channel, from step 0.
    /// A step is a one-step note at the channel's root key.
    SetSteps {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// One entry per step from step 0: true turns it on, false off. Step n
        /// starts at tick n * 24. Steps past the end of the list are left alone.
        steps: Vec<bool>,
        /// Velocity of new steps, 0 to 1; defaults to 0.8.
        #[serde(default)]
        velocity: Option<f32>,
    },
    /// Write piano roll notes for one channel in a pattern.
    WriteNotes {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Notes to write; starts are ticks from the pattern start.
        notes: Vec<NoteSpec>,
        /// add (default) keeps the lane's notes; replace_lane deletes them first.
        #[serde(default)]
        mode: WriteMode,
    },
    /// Delete notes of one channel in a pattern.
    ClearNotes {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Which notes: all (default), a tick range from the pattern start, or
        /// note ids from get_pattern.
        #[serde(default)]
        selection: NoteSelection,
    },
    /// Run a piano roll tool on one lane's notes, as one undo step.
    TransformNotes {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Notes; defaults to all.
        #[serde(default)]
        selection: NoteSelection,
        /// Narrows the selection.
        #[serde(default, rename = "where")]
        filter: NoteFilterSpec,
        /// Tool and settings.
        tool: NoteTool,
    },
    /// Add a playlist track, at the bottom unless `index` says where.
    AddPlaylistTrack {
        /// Track name; defaults to "Track <n>".
        #[serde(default)]
        name: Option<String>,
        /// Row to insert at, 0 for the top; defaults to the bottom.
        #[serde(default)]
        index: Option<usize>,
    },
    /// Insert a copy of a playlist track below it, with its name, color,
    /// height, mode and copies of its clips, as FL Studio's "Clone track".
    ClonePlaylistTrack {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
    },
    /// Delete a playlist track with its clips.
    DeletePlaylistTrack {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
    },
    /// Change one playlist track setting.
    SetPlaylistTrack {
        /// Playlist track id, from project_snapshot or the add_playlist_track result.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Setting and value.
        setting: PlaylistTrackSetting,
    },
    /// Solo a playlist track like Ctrl+clicking its mute switch; again unsolos.
    SoloPlaylistTrack {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
    },
    /// Name and color a track after its first clip (FL's Auto name).
    AutoNamePlaylistTrack {
        /// Playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
    },
    /// Place pattern clips in the playlist.
    PlacePatternClips {
        /// Clips to place.
        clips: Vec<PatternClipSpec>,
    },
    /// Place an audio file in the playlist as an audio clip.
    PlaceAudioClip {
        /// Playlist track id, from project_snapshot or the add_playlist_track result.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Absolute path to an audio file inside a library folder, from
        /// search_samples or browse_library.
        sample: PathBuf,
        /// Start in ticks from the song start.
        #[schemars(with = "u64")]
        start: Tick,
        /// Length in ticks; defaults to the whole file at the current tempo.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
        /// Mixer track index the clip's new audio channel feeds; defaults to 0 (master).
        #[serde(default)]
        #[schemars(with = "Option<u16>")]
        mixer_track: Option<MixerTrackIndex>,
    },
    /// Move clips in time or to other tracks.
    MoveClips {
        /// One entry per clip.
        moves: Vec<ClipMove>,
    },
    /// Set the length of clips, keeping their start. A pattern clip longer
    /// than its pattern repeats it.
    ResizeClips {
        /// One entry per clip.
        resizes: Vec<ClipResize>,
    },
    /// Delete clips.
    DeleteClips {
        /// Clip ids, from project_snapshot or the placing tool's result.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
    },
    /// Give clips their own copy of the pattern, audio channel or
    /// automation envelope they play, so editing it no longer changes other
    /// clips. Clips that share a source share one copy.
    MakeClipsUnique {
        /// Clip ids.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
    },
    /// FL's clip menu Chop.
    ChopClips {
        /// Clip ids.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
        /// Grid.
        grid: ChopGridSpec,
    },
    /// Change what a clip plays, or slide its content with the offset while
    /// it keeps its start and length (slip editing).
    SetClipSource {
        /// Clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// New source and offset.
        source: ClipSourceView,
    },
    /// Set an audio clip's fades, as dragging its top corners in FL Studio.
    /// Omitted fields keep their value. Overlapping audio clips on one track
    /// also crossfade on their own.
    SetAudioClipFades {
        /// Audio clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// Fade in length in ticks from the clip start, up to the clip length.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        fade_in: Option<Tick>,
        /// Fade out length in ticks before the clip end, up to the clip length.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        fade_out: Option<Tick>,
        /// Fade in shape.
        #[serde(default)]
        fade_in_curve: Option<FadeCurveSpec>,
        /// Fade out shape.
        #[serde(default)]
        fade_out_curve: Option<FadeCurveSpec>,
    },
    /// Time stretch, pitch shift and reverse an audio clip. Omitted fields
    /// keep their value.
    SetAudioClipStretch {
        /// Audio clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// New time stretch.
        #[serde(default)]
        stretch: Option<ClipStretchSpec>,
        /// Pitch shift in whole semitones, -12 to 12.
        #[serde(default)]
        semitones: Option<i16>,
        /// Fine pitch shift in cents, -100 to 100, added to the semitones.
        /// When only one of semitones and cents is given, the other comes
        /// from the current shift split at the nearest semitone.
        #[serde(default)]
        cents: Option<i16>,
        /// Scale the clip length with the stretch so the same audio stays
        /// in the clip. Defaults to true.
        #[serde(default)]
        resize: Option<bool>,
        /// Play the sample backwards.
        #[serde(default)]
        reverse: Option<bool>,
        /// Tape-style pitch: the shift also changes the speed, so +12
        /// semitones plays twice as fast.
        #[serde(default)]
        varispeed: Option<bool>,
        /// How the stretch is made: keep_pitch (time stretch) or resample
        /// (tape style: a longer clip also plays lower).
        #[serde(default)]
        stretch_mode: Option<StretchModeSpec>,
        /// Tempo the sample was recorded at. Kept with the clip whether or
        /// not it follows the song tempo.
        #[serde(default)]
        source_bpm: Option<f64>,
        /// Follow the song tempo from the source tempo (true), or play at
        /// the original speed (false). Applied after `stretch`.
        #[serde(default)]
        follow_tempo: Option<bool>,
    },
    /// Set an audio clip's gain, as FL's clip channel volume.
    SetAudioClipGain {
        /// Audio clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// Gain in dB, -60 to 24; 0 leaves the level unchanged.
        gain_db: f32,
    },
    /// Mute or unmute playlist clips of any kind.
    SetClipsMuted {
        /// Clip ids.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
        /// True silences the clips.
        muted: bool,
    },
    /// Add a named time marker to the playlist.
    AddTimeMarker {
        /// Position in ticks.
        #[schemars(with = "u64")]
        at: Tick,
        /// Marker name; defaults to "Marker <n>".
        #[serde(default)]
        name: Option<String>,
    },
    /// Rename or move a time marker, or set what playback does there.
    SetTimeMarker {
        /// Marker id.
        #[schemars(with = "u64")]
        marker: MarkerId,
        /// New name; omitted keeps it.
        #[serde(default)]
        name: Option<String>,
        /// New position in ticks; omitted keeps it.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        at: Option<Tick>,
        /// What song playback does on reaching it; omitted keeps it.
        #[serde(default)]
        action: Option<MarkerActionSpec>,
        /// Time signature from here, as "3/4"; "none" clears.
        #[serde(default)]
        signature: Option<String>,
    },
    /// Delete a time marker.
    DeleteTimeMarker {
        /// Marker id.
        #[schemars(with = "u64")]
        marker: MarkerId,
    },
    /// Set the playlist timeline selection, as Ctrl+drag on the ruler does.
    SetLoopRegion {
        /// First tick inside.
        #[schemars(with = "u64")]
        start: Tick,
        /// First tick after; must be after start.
        #[schemars(with = "u64")]
        end: Tick,
    },
    /// Clear the playlist timeline selection.
    ClearLoopRegion,
    /// Fill, replace or clear one slot of the launch grid.
    SetLaunchSlot {
        /// Playlist track id: the grid's column.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Scene row, 0 to 7.
        scene: u8,
        /// What the slot launches; omitted clears it.
        #[serde(default)]
        content: Option<LaunchContentSpec>,
        /// Reaction to a press; defaults to trigger.
        #[serde(default)]
        mode: Option<LaunchModeSpec>,
        /// MIDI key, 0 to 127, that presses it in performance mode.
        #[serde(default)]
        key: Option<u8>,
    },
    /// Turn performance mode on or off, or set its launch grid. Omitted
    /// fields keep their value.
    SetPerformanceMode {
        /// Launched clips play instead of the pattern or song.
        #[serde(default)]
        enabled: Option<bool>,
        /// When launches take effect; a new project uses bar.
        #[serde(default)]
        quantize: Option<LaunchQuantizeSpec>,
    },
    /// Change one mixer track setting.
    SetMixerTrack {
        /// Mixer track index: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Setting and value.
        setting: MixerSetting,
    },
    /// Set a post-fader send from one mixer track to another. Level 0 removes it.
    SetMixerSend {
        /// Source mixer track index, 1 to 32 (master has no sends).
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Destination mixer track index; not the source, and the route must not loop.
        #[schemars(with = "u16")]
        to: MixerTrackIndex,
        /// Linear gain, 0 to 2 (1 is unity); 0 removes the send.
        level: f32,
        /// FL's "Sidechain to this track": true feeds the destination's
        /// sidechain input (effects with a sidechain selector, such as the
        /// compressor and gate) instead of its audio. Leave out to keep the
        /// existing send's kind; new sends default to audio.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sidechain: Option<bool>,
    },
    /// Add an effect to a mixer track's chain.
    AddEffect {
        /// Mixer track index: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Effect processor id from list_processors with kind effect.
        processor: String,
        /// Chain position from 0, at most the current effect count; defaults
        /// to the end.
        #[serde(default)]
        index: Option<usize>,
    },
    /// Remove an effect slot.
    RemoveEffect {
        /// Effect slot id, from add_effect, get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// Move an effect slot to another position in its chain.
    MoveEffect {
        /// Effect slot id, from add_effect, get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// New chain position, 0 is first, below the chain's effect count.
        index: usize,
    },
    /// Swap the processor of an effect slot, keeping its position, mix and
    /// enabled state. The new processor starts from its defaults.
    ReplaceEffect {
        /// Effect slot id, from add_effect, get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Effect processor id from list_processors with kind effect.
        processor: String,
    },
    /// Unmute every mixer track and end every solo.
    UnmuteAllMixerTracks,
    /// Change one effect slot setting.
    SetEffect {
        /// Effect slot id, from add_effect, get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Setting and value.
        setting: EffectSetting,
    },
    /// Set a processor parameter, in the parameter's plain units.
    SetProcessorParam {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Parameter id from get_processor_params.
        param: u32,
        /// Value in the parameter's plain units, inside the min..max that
        /// get_processor_params lists; omitted returns it to the default.
        #[serde(default)]
        value: Option<f64>,
    },
    /// Replace an instrument channel's or effect slot's processor state with
    /// a preset for the same processor. Every parameter takes the preset's
    /// value.
    LoadPreset {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Factory preset id or user preset file.
        preset: PresetSpec,
    },
    /// Randomize a built-in instrument's or effect's parameters inside their
    /// ranges. Gain, output and other level parameters stay put.
    RandomizeProcessor {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// subtle or wild.
        amount: RandomAmountSpec,
        /// Same seed, same result; omitted picks one.
        #[serde(default)]
        seed: Option<u64>,
    },
    /// Run a CLAP, VST3 or Audio Unit plugin in its own process, or not.
    SetPluginSandbox {
        /// Channel or slot.
        owner: ProcessorOwner,
        /// Omitted follows the app default.
        #[serde(default)]
        sandbox: Option<bool>,
    },
    /// Load an impulse response file into a convolver effect slot, or change
    /// its stretch. Loading a file also selects the `Loaded file` impulse.
    /// Other parameters keep their values.
    SetEffectImpulse {
        /// Effect slot id of an `openstudio.convolver`, from add_effect,
        /// get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Absolute path to an audio file inside a library folder; omitted
        /// keeps the loaded file.
        #[serde(default)]
        file: Option<PathBuf>,
        /// Time factor for every impulse, 0.5 to 2; omitted keeps the current
        /// stretch.
        #[serde(default)]
        stretch: Option<f64>,
    },
    /// Replace one pattern's curves in an `openstudio.stutter` (Reelcut) or
    /// `openstudio.slackline` slot.
    SetStutterPattern {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// 1 to 16, or 1 to 36 on Slackline.
        pattern: u8,
        /// Omitted keeps it.
        #[serde(default)]
        volume: Option<Vec<Vec<f32>>>,
        /// Omitted keeps it.
        #[serde(default)]
        time: Option<Vec<Vec<f32>>>,
    },
    /// Edit the plugin chain of a Weave (`openstudio.weave`) effect or Weave
    /// Synth (`openstudio.weave_synth`) channel, in order, all or nothing.
    EditChain {
        /// Channel or slot that holds the Weave.
        owner: ProcessorOwner,
        /// Changes.
        ops: Vec<ChainOp>,
    },
    /// Create an automation envelope, optionally placed as a playlist clip.
    CreateAutomation {
        /// Envelope name; defaults to "Automation".
        #[serde(default)]
        name: Option<String>,
        /// What it drives.
        target: AutomationTargetSpec,
        /// At least two points, times in ticks from the envelope start, the
        /// last after tick 0; values are knob positions 0 to 1. The clip ends
        /// at the last point. Omitted holds the target's value for a bar.
        #[serde(default)]
        points: Vec<PointSpec>,
        /// Playlist track and song tick for its clip; omitted creates no clip,
        /// and the envelope does nothing until a clip plays it.
        #[serde(default)]
        place: Option<ClipPlacement>,
        /// Owning pattern instead of a clip: plays with it.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
    },
    /// Replace the points of an automation envelope.
    SetAutomationPoints {
        /// Automation id, from project_snapshot or the create_automation result.
        #[schemars(with = "u32")]
        automation: AutomationId,
        /// As for create_automation; omitted keeps them.
        #[serde(default)]
        points: Vec<PointSpec>,
        /// Then draw an LFO over a stretch.
        #[serde(default)]
        lfo: Option<LfoFillSpec>,
    },
    /// Delete an automation envelope with its clips.
    DeleteAutomation {
        /// Automation id, from project_snapshot or the create_automation result.
        #[schemars(with = "u32")]
        automation: AutomationId,
    },
    /// Create a peak controller (FL's Fruity Peak Controller): it follows the
    /// level of a mixer track and drives linked targets. Returns its id.
    CreatePeakController {
        /// Mixer track whose level is followed: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        source: MixerTrackIndex,
        /// Display name; defaults to "Peak Controller N".
        #[serde(default)]
        name: Option<String>,
        /// Targets to drive right away, as for link_peak_controller.
        #[serde(default)]
        targets: Vec<AutomationTargetSpec>,
    },
    /// Change one peak controller setting.
    SetPeakController {
        /// Peak controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// Setting and value.
        setting: PeakControllerSetting,
    },
    /// Link a peak controller to a target it drives: any automation target,
    /// such as a processor parameter or a mixer volume. At most 16 per controller.
    LinkPeakController {
        /// Peak controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// What it drives.
        target: AutomationTargetSpec,
    },
    /// Remove a target from a peak controller.
    UnlinkPeakController {
        /// Peak controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// A target it drives.
        target: AutomationTargetSpec,
    },
    /// Delete a peak controller and its links.
    DeletePeakController {
        /// Peak controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
    },
    /// Set the global channel rack swing. Off-beat steps play late.
    SetSwing {
        /// 0 (straight) to 1 (full swing, half a step late).
        amount: f32,
    },
    /// Set how MIDI input reads MPE controllers. Fields left out keep their
    /// value.
    SetMpe {
        /// Which channels carry one note each.
        #[serde(default)]
        mode: Option<MpeModeSpec>,
        /// Member channels of a manual zone, 1 to 15.
        #[serde(default)]
        members: Option<u8>,
        /// Semitones of a full per-note bend, 1 to 96.
        #[serde(default)]
        bend_range: Option<u8>,
    },
    /// Clone a channel with its notes in every pattern, right below it.
    CloneChannel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Move a channel to another rack position.
    MoveChannel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// New rack position, 0 is the top.
        index: usize,
    },
    /// Replace a channel's steps in a pattern with one every `every` steps
    /// from step `offset`, as FL's "Fill each N steps". Piano roll notes stay.
    FillSteps {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Step spacing, 1 or more (2, 4 and 8 in FL's menu).
        every: u32,
        /// First step to fill, 0 to `every` - 1. Default 0.
        #[serde(default)]
        offset: u32,
        /// Velocity of the new steps, 0 to 1.
        #[serde(default)]
        velocity: Option<f32>,
        /// MIDI key the steps play, 0 to 127. Only steps on this key are
        /// replaced, so one drum kit channel can hold several lanes (36
        /// kick, 38 snare). Default: the lane's key, else the sampler's
        /// root key or 60.
        #[serde(default)]
        key: Option<u8>,
    },
    /// Shift, reverse or randomize a channel's steps in a pattern, within
    /// the steps the channel plays. Piano roll notes stay.
    TransformSteps {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// What to do.
        transform: StepOpSpec,
        /// MIDI key of the steps, 0 to 127; default the lane's key.
        #[serde(default)]
        key: Option<u8>,
    },
    /// Rename a rack filter group on every channel in it, or delete it.
    RenameChannelGroup {
        /// Group name.
        group: String,
        /// New name; null deletes the group and leaves its channels unsorted.
        name: Option<String>,
    },
    /// Route a channel to the lowest mixer insert no channel feeds yet.
    AssignFreeMixerTrack {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Import a Standard MIDI File (type 0 or 1), as FL's File > Import >
    /// MIDI file. Without `channel`, each track (type 1) or MIDI channel
    /// (type 0) becomes a new instrument channel. With `channel`, every
    /// note goes into that channel's piano roll.
    ImportMidi {
        /// Absolute path to a .mid file.
        path: PathBuf,
        /// Channel that gets every note; omitted adds one channel per part.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        channel: Option<ChannelId>,
        /// Pattern to write into; omitted creates a pattern named after the file.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
        /// Instrument processor id of new channels; defaults to openstudio.synth.
        #[serde(default)]
        processor: Option<String>,
        /// With `channel` and `pattern`: delete the lane's notes first.
        #[serde(default)]
        replace: bool,
        /// Take the song tempo and time signature from the file; defaults to
        /// true without `channel` and false with it.
        #[serde(default)]
        set_tempo: Option<bool>,
    },
    /// Link a MIDI controller to a value, as FL's "Link to controller" and
    /// its Remote control settings. A link on the same control (source,
    /// number and channel) is replaced.
    LinkController {
        /// Controller number or note key, 0 to 127; 0 for pitch_bend.
        cc: u8,
        /// MIDI channel, 0 to 15; omitted listens on every channel.
        #[serde(default)]
        midi_channel: Option<u8>,
        /// What the control moves.
        target: LinkTargetSpec,
        /// Note: cc is the key, velocity while held. pitch_bend: cc 0.
        #[serde(default)]
        source: LinkSourceSpec,
        /// Knob position 0 to 1 at the lowest value; default 0.
        #[serde(default)]
        min: Option<f32>,
        /// Knob position at the highest value; default 1. Below min inverts.
        #[serde(default)]
        max: Option<f32>,
        #[serde(default)]
        curve: LinkCurveSpec,
        /// Soft takeover: move the value only once the control reaches it.
        #[serde(default)]
        pickup: bool,
        /// Relative codes are for endless encoders, source cc only.
        #[serde(default)]
        encoder: EncoderModeSpec,
        /// MIDI feedback: when the value moves (automation, mouse, these
        /// tools), the app sends its position back to the controller's MIDI
        /// output so motorised faders and LED rings follow. Not for
        /// transport targets.
        #[serde(default)]
        feedback: bool,
    },
    /// Remove the link of one control.
    UnlinkController {
        /// Controller number or note key, 0 to 127; 0 for pitch_bend.
        cc: u8,
        /// MIDI channel as given to link_controller; omitted means the link
        /// that listens on every channel.
        #[serde(default)]
        midi_channel: Option<u8>,
        /// Note: cc is the key, velocity while held. pitch_bend: cc 0.
        #[serde(default)]
        source: LinkSourceSpec,
    },
    /// Load a loop into a Loop Slicer channel (processor openstudio.slicer)
    /// and cut it into slices. Slice n plays on the slicer's base key + n.
    LoadSlicerLoop {
        /// Channel id of a Loop Slicer instrument channel.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Absolute path to an audio file; omitted cuts the loaded loop again.
        #[serde(default)]
        sample: Option<PathBuf>,
        /// How to cut it; defaults to one slice per transient.
        #[serde(default)]
        slicing: SliceSpec,
    },
    /// Set the sample of one Drum Pads pad (processor openstudio.pads).
    LoadDrumPad {
        /// Channel id of a Drum Pads instrument channel.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Pad index, 0 to 15.
        pad: u8,
        /// Absolute path to an audio file, from search_samples or browse_library.
        sample: PathBuf,
        /// Velocity layer, 0 to 3, softest first; a new layer goes at the next
        /// free index. Omitted replaces every layer with this sample.
        #[serde(default)]
        layer: Option<u8>,
    },
    /// Set the sample a Grain Cloud channel (processor openstudio.grain)
    /// sprays grains from or a Filament channel (openstudio.filament)
    /// resynthesizes, keeping its parameters.
    LoadGrainSample {
        /// Channel id of a Grain Cloud or Filament instrument channel.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Absolute path to an audio file, from search_samples or browse_library.
        /// Filament also takes a .png, read as a spectrum.
        sample: PathBuf,
    },
    /// Replace a Loop Slicer channel's notes in a pattern with one note per
    /// slice, so the pattern replays the loop at the project tempo.
    DumpSlices {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel id of a Loop Slicer instrument channel with a loop loaded.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Seed that shuffles the slice order; omitted keeps the loop's order.
        #[serde(default)]
        shuffle: Option<u64>,
    },
    /// Write a rhythm that plays the slices of a Loop Slicer in any order,
    /// with stutters and pitch ramps, replacing the channel's notes.
    ChopPattern(ChopPatternSpec),
    /// Make another take of a loop recording the active one, as choosing a
    /// take after FL loop recording. Note takes swap the recorded channels'
    /// notes in the pattern (edits to the active take are kept with it);
    /// audio takes unmute the chosen clip and mute the others.
    SelectTake {
        /// Take group id, from project_snapshot's takes.
        group: u32,
        /// Take index, from 0 (the first pass).
        take: u32,
    },
    /// Point an audio clip or a sampler at another audio file. Clips longer
    /// than the new audio are cut to it.
    ReplaceSample {
        /// What plays the file.
        target: SampleTargetSpec,
        /// Absolute path to an audio file.
        sample: PathBuf,
    },
    /// Create an internal controller: peak (mixer track level), envelope
    /// (drawn envelope restarted by a channel's notes), keyboard (a channel's
    /// note pitch and velocity), formula (expression of a, b, c, time and
    /// beat) or xy (two-axis pad). Returns its id.
    CreateInternalController {
        /// Kind and what it reads.
        kind: ControllerKindSpec,
        /// Display name; defaults to the kind's name and a number.
        #[serde(default)]
        name: Option<String>,
        /// Targets to drive right away, as for link_internal_controller.
        #[serde(default)]
        targets: Vec<ControllerLinkSpec>,
    },
    /// Change one internal controller setting.
    SetInternalController {
        /// Controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// Setting and value.
        setting: ControllerSetting,
    },
    /// Link an internal controller output to a target, with the knob range
    /// it sweeps. Linking a linked target again changes its range. At most
    /// 16 targets per controller.
    LinkInternalController {
        /// Controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// What it drives.
        target: AutomationTargetSpec,
        /// Output index: 0, or 1 for the Y axis of xy or the velocity of keyboard.
        #[serde(default)]
        output: u8,
        /// Knob position at output 0, 0 to 1; defaults to 0.
        #[serde(default)]
        min: Option<f32>,
        /// Knob position at output 1, 0 to 1; defaults to 1. Below min inverts.
        #[serde(default)]
        max: Option<f32>,
        /// Bend of the output-to-knob curve, -1 to 1; defaults to 0 (linear).
        #[serde(default)]
        curve: Option<f32>,
    },
    /// Remove a target from an internal controller.
    UnlinkInternalController {
        /// Controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
        /// A target it drives.
        target: AutomationTargetSpec,
    },
    /// Delete an internal controller of any kind and its links.
    DeleteInternalController {
        /// Controller id, from project_snapshot or the create result.
        #[schemars(with = "u32")]
        controller: ControllerId,
    },
}
