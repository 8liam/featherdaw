//! The `Response` enum.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    AutomationId, ChannelId, ClipId, ControllerId, EffectSlotId, MarkerId, MixerTrackIndex, NoteId,
    PatternId, PlaylistTrackId, SampleId, Tick,
};

use super::chain::ChainView;
use super::detail::*;
use super::snapshot::{ClipSummary, ProjectInfo, Snapshot};
use super::stats::PatternStatsView;
use super::ui::UiView;
use crate::chop::{AudioAnalysisView, ChopSliceView, MidiPartView};
use crate::model::TemplateView;

/// The result of a command, query or session request. Every id the request
/// created is returned so the client can refer to it next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Response {
    /// The request succeeded and created nothing.
    Done,
    /// A channel was added.
    ChannelAdded {
        /// New channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Sample it plays, if any.
        #[schemars(with = "Option<u64>")]
        sample: Option<SampleId>,
    },
    /// A channel was routed to a free mixer insert.
    MixerTrackAssigned {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Mixer insert it now feeds.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// A loop was loaded into a Loop Slicer and sliced.
    LoopSliced {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Start of each slice in seconds from the loop start. Slice n plays
        /// on the base key + n.
        starts_secs: Vec<f64>,
        /// Tempo of the grid, for beat slicing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bpm: Option<f64>,
    },
    /// Audio was cut into a Loop Slicer channel.
    AudioChopped {
        /// Loop Slicer channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Slices by start; slice n is entry n.
        slices: Vec<ChopSliceView>,
        /// Tempo of the grid, for beat slicing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bpm: Option<f64>,
    },
    /// Audio was turned into notes.
    AudioToMidi {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Notes written, per channel and drum.
        parts: Vec<MidiPartView>,
    },
    /// A chop pattern was written.
    ChopsWritten {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Slice of each hit.
        slices: Vec<usize>,
        /// Notes written, counting roll repeats.
        notes: usize,
        /// Ticks from the first tick to the end of the last hit.
        #[schemars(with = "u64")]
        length: Tick,
    },
    /// Audio was measured.
    AudioAnalyzed(AudioAnalysisView),
    /// A pattern was created.
    PatternCreated {
        /// New pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// Steps were turned on or off.
    StepsSet {
        /// Ids of the notes added for steps turned on.
        #[schemars(with = "Vec<u64>")]
        added: Vec<NoteId>,
        /// Number of notes removed for steps turned off.
        removed: usize,
    },
    /// Notes were written.
    NotesWritten {
        /// New note ids, in the order given.
        #[schemars(with = "Vec<u64>")]
        notes: Vec<NoteId>,
        /// Number of notes deleted first.
        removed: usize,
    },
    /// Notes were deleted.
    NotesCleared {
        /// Number of notes deleted.
        removed: usize,
    },
    /// A piano roll tool ran.
    NotesTransformed {
        /// Notes changed in place.
        changed: usize,
        /// New note ids (chop pieces, arpeggio notes).
        #[schemars(with = "Vec<u64>")]
        added: Vec<NoteId>,
        /// Notes deleted (glued or arpeggiated away).
        removed: usize,
    },
    /// A playlist track was added.
    TrackAdded {
        /// New playlist track id.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
    },
    /// Clips now play their own copies of their sources.
    ClipsMadeUnique {
        /// The clips in the order given, with their new sources.
        clips: Vec<ClipSummary>,
    },
    /// Clips were chopped.
    ClipsChopped {
        /// Every piece, left to right; the first piece of each clip keeps its id.
        clips: Vec<ClipSummary>,
    },
    /// A time marker was added.
    MarkerAdded {
        /// New marker id.
        #[schemars(with = "u64")]
        marker: MarkerId,
    },
    /// Pattern clips were placed.
    ClipsPlaced {
        /// New clip ids, in the order given.
        #[schemars(with = "Vec<u64>")]
        clips: Vec<ClipId>,
    },
    /// An audio clip was placed.
    AudioClipPlaced {
        /// New clip id.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// Audio clip channel that plays it.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Sample id in the project pool.
        #[schemars(with = "u64")]
        sample: SampleId,
        /// Clip length in ticks.
        #[schemars(with = "u64")]
        length: Tick,
    },
    /// An audio clip's fades, stretch or pitch changed.
    AudioClipSet {
        /// The clip as it is now.
        clip: ClipSummary,
    },
    /// An effect was added.
    EffectAdded {
        /// New effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// An automation envelope was created.
    AutomationCreated {
        /// New automation id.
        #[schemars(with = "u32")]
        automation: AutomationId,
        /// Its playlist clip, if one was placed.
        #[schemars(with = "Option<u64>")]
        clip: Option<ClipId>,
    },
    /// A peak controller was created.
    PeakControllerCreated {
        /// New peak controller id.
        #[schemars(with = "u32")]
        controller: ControllerId,
    },
    /// An internal controller other than a peak controller was created.
    ControllerCreated {
        /// New controller id.
        #[schemars(with = "u32")]
        controller: ControllerId,
    },
    /// A MIDI file was imported.
    MidiImported {
        /// Pattern that got the notes.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channels that got notes: the new ones in file order, or the one named.
        #[schemars(with = "Vec<u32>")]
        channels: Vec<ChannelId>,
        /// Notes added.
        notes: usize,
        /// Song tempo after the import.
        tempo_bpm: f64,
    },
    /// A MIDI file was written.
    MidiExported {
        /// File written.
        path: PathBuf,
        /// Tracks with notes, one per channel.
        tracks: usize,
        /// Notes written.
        notes: usize,
    },
    /// What a visualizer effect shows now.
    VisualizerReadout {
        /// Effect slot read.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Rate the effect runs at.
        sample_rate: u32,
        /// Decaying peak in dBFS, left then right.
        peak_db: [f32; 2],
        /// Smoothed RMS in dBFS, left then right.
        rms_db: [f32; 2],
        /// Spectrum of the mono mix of the last frames, low to high.
        bands: Vec<SpectrumBandView>,
    },
    /// What a built-in effect's meters show now.
    EffectMeters {
        /// Effect slot read.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Decaying input peak in dBFS, left then right.
        input_db: [f32; 2],
        /// Decaying output peak in dBFS, left then right.
        output_db: [f32; 2],
        /// Gain the effect takes away now, in dB, 0 or more. 0 for effects
        /// that do not reduce gain.
        reduction_db: f32,
        /// Output correlation of left and right: 1 mono, 0 unrelated, -1
        /// out of phase.
        correlation: f32,
        /// Share of the output that is side rather than mid, 0 to 1.
        width: f32,
        /// Gain meters the effect names itself, as its editor draws them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        gains: Vec<GainMeterView>,
    },
    /// An audio file was edited and written, and placed when asked.
    AudioFileEdited {
        /// File written.
        path: PathBuf,
        /// Frames per channel.
        frames: usize,
        /// Frames per second, the source's own.
        sample_rate: u32,
        /// Channel count.
        channels: u16,
        /// Largest absolute sample.
        peak: f32,
        /// New audio clip id, when the file was placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        clip: Option<ClipId>,
        /// Audio clip channel that plays it, when placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u32>")]
        channel: Option<ChannelId>,
        /// Clip length in ticks, when placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
    },
    /// The notes sung in an audio file, after a pitch edit.
    Pitch {
        /// File the notes were found in.
        source: PathBuf,
        /// Length of the result.
        duration_secs: f64,
        /// Notes in time order; their index is the `note` of an edit.
        notes: Vec<PitchNoteView>,
        /// New WAV, after a render.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<PathBuf>,
        /// Largest absolute sample of the render.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        peak: Option<f32>,
        /// Clip edited, when the request named one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        clip: Option<ClipId>,
        /// Channel the clip or the new pattern plays.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u32>")]
        channel: Option<ChannelId>,
        /// New pattern.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
        /// Notes in the new pattern: those the clip plays.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        midi_notes: Option<usize>,
    },
    /// A zipped project package was written.
    PackageExported {
        /// File written.
        path: PathBuf,
        /// Sample, impulse and patch files bundled with the project.
        files: usize,
        /// Referenced files that were not found, so the package lacks them.
        missing: Vec<PathBuf>,
    },
    /// The built-in and user templates.
    Templates {
        /// Built-in templates, in menu order.
        builtin: Vec<TemplateView>,
        /// User template names, sorted.
        user: Vec<String>,
    },
    /// The project was saved as a user template.
    TemplateSaved {
        /// Template name.
        name: String,
        /// File written.
        path: PathBuf,
    },
    /// A user preset was saved or renamed.
    PresetSaved {
        /// Preset name.
        name: String,
        /// File written.
        path: PathBuf,
    },
    /// Every MIDI controller link.
    ControllerLinks {
        /// Links in the order they were made.
        links: Vec<ControllerLinkView>,
    },
    /// Played notes from the score log were written into a pattern.
    ScoreLogDumped {
        /// Pattern that got the notes.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Channel that got the notes.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Notes added; 0 when nothing was played in the window.
        notes: usize,
    },
    /// Results of a batch, in order.
    Batch {
        /// One response per command.
        responses: Vec<Response>,
    },
    /// Project overview.
    Info(ProjectInfo),
    /// Compact project summary.
    Snapshot(Snapshot),
    /// Every note of a pattern.
    Pattern(PatternDetail),
    /// One mixer track with its effects.
    MixerTrack(MixerTrackDetail),
    /// One automation envelope with its points.
    Automation(AutomationDetail),
    /// Hit density of patterns and song sections.
    PatternStats(PatternStatsView),
    /// Processor kinds that can be added.
    Processors {
        /// Catalog entries.
        processors: Vec<ProcessorView>,
    },
    /// The chain of a Weave.
    Chain(ChainView),
    /// A chain was edited.
    ChainEdited {
        /// Ids of the nodes added, in order.
        added: Vec<u32>,
    },
    /// Parameters of a processor.
    Params {
        /// Parameters in display order.
        params: Vec<ParamView>,
    },
    /// Library folders.
    LibraryFolders {
        /// Folders in browser order.
        folders: Vec<FolderView>,
    },
    /// Library files and folders.
    LibraryEntries {
        /// Matching entries.
        entries: Vec<EntryView>,
        /// Whether more matched than were returned.
        truncated: bool,
    },
    /// Audio file properties.
    SampleInfo(SampleInfoView),
    /// A project was opened.
    Opened {
        /// File read.
        path: PathBuf,
        /// Samples whose files were not found.
        #[schemars(with = "Vec<u64>")]
        missing_samples: Vec<SampleId>,
    },
    /// An FL Studio project was read into a new, untitled project.
    FlpImported {
        /// File read.
        path: PathBuf,
        /// Channels imported.
        channels: usize,
        /// Patterns imported.
        patterns: usize,
        /// Playlist clips imported.
        clips: usize,
        /// Samples whose files were not found.
        #[schemars(with = "Vec<u64>")]
        missing_samples: Vec<SampleId>,
        /// What did not carry over, one line each.
        warnings: Vec<String>,
    },
    /// The project was saved.
    Saved {
        /// File written.
        path: PathBuf,
    },
    /// An audio file was rendered.
    Rendered(RenderReport),
    /// The master mix and one file per mixer track were rendered.
    StemsRendered(StemsReport),
    /// Clips were rendered to one audio file that replaced them.
    Consolidated {
        /// Audio file written.
        path: PathBuf,
        /// New audio clip.
        #[schemars(with = "u64")]
        clip: ClipId,
        /// Audio clip channel that plays it.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Playlist track it sits on.
        #[schemars(with = "u32")]
        track: PlaylistTrackId,
        /// Start in ticks.
        #[schemars(with = "u64")]
        start: Tick,
        /// Length in ticks.
        #[schemars(with = "u64")]
        length: Tick,
        /// Clips it replaced, now deleted.
        #[schemars(with = "Vec<u64>")]
        replaced: Vec<ClipId>,
    },
    /// A stretch was rendered to a file.
    Resampled {
        /// WAV written.
        path: PathBuf,
        /// First tick rendered.
        #[schemars(with = "u64")]
        start: Tick,
        /// File length.
        seconds: f64,
        /// Frames per second.
        sample_rate: u32,
        /// Largest absolute sample; 0 means silence.
        peak: f32,
        /// New audio clip, when placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        clip: Option<ClipId>,
        /// Audio clip channel that plays it, when placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u32>")]
        channel: Option<ChannelId>,
        /// Playlist track it sits on, when placed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u32>")]
        track: Option<PlaylistTrackId>,
        /// Clips cut, deleted or given a copy of their pattern without the
        /// source.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(with = "Vec<u64>")]
        replaced: Vec<ClipId>,
    },
    /// An undo or redo step ran.
    History {
        /// Label of the step, or null when there was nothing to do.
        label: Option<String>,
    },
    /// Session state.
    Status(SessionStatus),
    /// What the running app shows.
    Ui(UiView),
    /// Handshake reply.
    Hello {
        /// Protocol version the server speaks.
        protocol_version: u32,
        /// Whether the server is the running app.
        live: bool,
    },
}

impl Response {
    /// Clip, channel and length of the audio clip this reply, or one in this
    /// batch, placed.
    pub(crate) fn placed_clip(&self) -> Option<(ClipId, ChannelId, Tick)> {
        match self {
            Self::AudioClipPlaced {
                clip,
                channel,
                length,
                ..
            } => Some((*clip, *channel, *length)),
            Self::Batch { responses } => responses.iter().find_map(Self::placed_clip),
            _ => None,
        }
    }
}
