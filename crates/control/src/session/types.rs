//! Session request types and the headless session.

use std::path::PathBuf;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, ClipId, PatternId, Project, Tick};
use studio_plugin::Registry;
use studio_project::History;

use crate::library::Library;
use crate::model::{
    AudioFormatSpec, BitDepthSpec, PanelSpec, PatternEditorSpec, PlayModeSpec, RangeSpec, TailSpec,
    TemplateSpec,
};

/// File, render and history requests. Handled by the headless session and
/// by the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionCommand {
    /// Replace the open project with a new one from the default template.
    New {
        /// Project name.
        #[serde(default)]
        name: Option<String>,
    },
    /// Open a project file.
    Open {
        /// Absolute path to a .osp file.
        path: PathBuf,
    },
    /// Save the project.
    Save {
        /// Absolute path; omitted saves to the file it came from.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    /// Render the song, or a stretch of it, to a WAV, FLAC, MP3 or Ogg file.
    Render(RenderSpec),
    /// Render the master mix and one file per mixer track into a folder.
    RenderStems(StemSpec),
    /// Render clips to one audio file and replace them with an audio clip
    /// on the earliest clip's track, as one undo step.
    Consolidate(ConsolidateSpec),
    /// Write notes to a Standard MIDI File (type 1, one track per channel,
    /// with the tempo and time signature), as FL's File > Export > MIDI file.
    ExportMidi {
        /// Absolute path of the .mid file to write.
        path: PathBuf,
        /// Pattern to export from its start; omitted exports the playlist
        /// arrangement.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
    },
    /// Write the project and every sample, impulse and patch file it uses
    /// into one .zip with relative paths, as FL's File > Export > Zipped
    /// loop package.
    ExportPackage {
        /// Absolute path of the .zip file to write.
        path: PathBuf,
    },
    /// Unpack a .zip package into a folder and open its project.
    OpenPackage {
        /// Absolute path to a .zip package.
        path: PathBuf,
        /// Absolute folder to unpack into, missing or empty; defaults to a
        /// folder named after the zip, beside it.
        #[serde(default)]
        dir: Option<PathBuf>,
    },
    /// Replace the open project with a new, untitled one from a template,
    /// as FL's File > New from template.
    NewFromTemplate {
        /// Which template.
        template: TemplateSpec,
    },
    /// Save the open project as a user template, replacing one with the
    /// same name. The project keeps its own file.
    SaveTemplate {
        /// Template name: a file name without extension.
        name: String,
    },
    /// List the built-in and user templates.
    ListTemplates,
    /// Undo the last step.
    Undo,
    /// Redo the last undone step.
    Redo,
}

/// A render request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderSpec {
    /// Absolute path of the file to write. The extension picks the format
    /// when `format` is omitted.
    pub path: PathBuf,
    /// Frames per second; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// File format; defaults to the path's extension.
    #[serde(default)]
    pub format: Option<AudioFormatSpec>,
    /// Sample format of WAV and FLAC; defaults to 16-bit. float32 is WAV only.
    #[serde(default)]
    pub bit_depth: Option<BitDepthSpec>,
    /// Sound past the end: leave (default, one second), cut or wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
    /// Stretch to render; defaults to the whole song.
    #[serde(default)]
    pub range: Option<RangeSpec>,
    /// MP3 bitrate in kbps; defaults to 320.
    #[serde(default)]
    pub mp3_kbps: Option<u32>,
    /// Ogg Vorbis quality, -1 to 10; defaults to 6.
    #[serde(default)]
    pub ogg_quality: Option<i8>,
}

/// A stem render request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StemSpec {
    /// Absolute path of an existing folder for the files.
    pub dir: PathBuf,
    /// Start of every file name; defaults to the project name.
    #[serde(default)]
    pub name: Option<String>,
    /// Frames per second; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// File format; defaults to wav.
    #[serde(default)]
    pub format: Option<AudioFormatSpec>,
    /// Sample format of WAV and FLAC; defaults to 16-bit. float32 is WAV only.
    #[serde(default)]
    pub bit_depth: Option<BitDepthSpec>,
    /// Sound past the end: leave (default, one second), cut or wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
    /// Stretch to render; defaults to the whole song.
    #[serde(default)]
    pub range: Option<RangeSpec>,
    /// MP3 bitrate in kbps; defaults to 320.
    #[serde(default)]
    pub mp3_kbps: Option<u32>,
    /// Ogg Vorbis quality, -1 to 10; defaults to 6.
    #[serde(default)]
    pub ogg_quality: Option<i8>,
}

/// A consolidate request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsolidateSpec {
    /// Pattern or audio clip ids, from project_snapshot.
    #[schemars(with = "Vec<u64>")]
    pub clips: Vec<ClipId>,
    /// Absolute folder for the audio file, created if missing; defaults to
    /// a "Rendered" folder next to the project file.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// Frames per second; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Sound past the clips' end: leave (default, one second), cut or wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
}

/// Transport and selection requests. They change what the running app plays
/// or shows, not the saved song, so only the app handles them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCommand {
    /// Start playback.
    Play,
    /// Stop playback and return to the start.
    Stop,
    /// Choose pattern or song playback.
    SetPlayMode {
        /// Play mode.
        mode: PlayModeSpec,
    },
    /// Move the playhead.
    SetPosition {
        /// Position in ticks (96 per quarter note) from the song or pattern start.
        #[schemars(with = "u64")]
        position: Tick,
    },
    /// Make a pattern the selected one in the channel rack and piano roll.
    SelectPattern {
        /// Pattern id, from project_snapshot or the create_pattern result.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// Open a panel, bring it to the front and focus it. An open panel stays
    /// open.
    ShowPanel {
        /// Which panel.
        panel: PanelSpec,
    },
    /// Make a channel the only selected one, the piano roll's target.
    SelectChannel {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Show a channel's notes in the piano roll, as the channel rack's
    /// "Piano roll" menu item does.
    OpenPianoRoll {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Pattern to make current first; omitted keeps the current one.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
    },
    /// Open a pattern the way double-clicking its playlist clip does: the
    /// piano roll when it holds piano roll notes, else the channel rack.
    EditPattern {
        /// Pattern id, from project_snapshot or the create_pattern result.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Open the other editor, like Alt+double-click.
        #[serde(default)]
        alternate: bool,
    },
    /// Report the current pattern, selected channels, open panels and
    /// transport. Changes nothing.
    DescribeUi,
    /// Write the notes played on MIDI inputs in the last minutes into the
    /// current pattern, for the selected channel, as FL's "Dump score log
    /// to selected pattern". The first note lands on the pattern start.
    DumpScoreLog {
        /// How far back to look, in minutes; defaults to the whole log.
        #[serde(default)]
        minutes: Option<u32>,
    },
    /// Choose where double-clicked pattern clips and `edit_pattern` open,
    /// as the playlist's "Edit patterns in" menu does. Lasts for the session.
    SetEditPatternsIn {
        /// Where patterns open.
        editor: PatternEditorSpec,
    },
    /// Change what a recording captures, as FL's record filter. Omitted
    /// fields keep their value. Lasts for the session. Applies to the next
    /// recording.
    SetRecordFilter {
        /// Record notes.
        #[serde(default)]
        notes: Option<bool>,
        /// Record audio input.
        #[serde(default)]
        audio: Option<bool>,
        /// Record automation from control moves during song playback.
        #[serde(default)]
        automation: Option<bool>,
        /// Snap recorded note starts to the grid.
        #[serde(default)]
        quantize: Option<bool>,
        /// Keep each pattern loop pass as a take.
        #[serde(default)]
        loop_takes: Option<bool>,
    },
}

/// One open project with its file, undo history, processor registry and,
/// once a library request arrives, the scanned library. Handles every
/// request kind except live ones.
pub struct Session {
    pub(super) project: Project,
    pub(super) path: Option<PathBuf>,
    pub(super) history: History,
    pub(super) dirty: bool,
    pub(super) registry: Arc<Registry>,
    pub(super) library: Option<Library>,
    /// User templates folder; `None` uses the one in the config directory.
    pub(super) templates_dir: Option<PathBuf>,
}
