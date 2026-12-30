//! Workspace state types.

use gpui::{Entity, SharedString};
use smallvec::SmallVec;
use studio_core::{ChannelId, PanelKind, PatternId, PlayMode, Snap};

use crate::project_store::ProjectStore;
use crate::types::{EditTool, PanelVisibility};

/// Selected channels, rarely more than a handful.
pub type ChannelSelection = SmallVec<[ChannelId; 8]>;

/// UI selection and modes. Change fields through the setters so views redraw.
pub struct WorkspaceState {
    pub(crate) project: Entity<ProjectStore>,
    /// Whether the transport plays a click.
    pub metronome: bool,
    /// Whether playback starts a recording.
    pub record_armed: bool,
    /// What a recording captures.
    pub record_filter: RecordFilter,
    /// Whether recording from a stop starts with a count-in.
    pub count_in: bool,
    /// How many bars the count-in lasts, within `COUNT_IN_BARS_RANGE`.
    pub count_in_bars: u8,
    /// Pattern shown by the rack and piano roll.
    pub current_pattern: PatternId,
    /// Selected channels.
    pub selected_channels: ChannelSelection,
    /// Pattern or song playback.
    pub play_mode: PlayMode,
    /// Grid for edits.
    pub snap: Snap,
    /// Active editing tool.
    pub tool: EditTool,
    /// Whether letter keys play notes.
    pub typing_piano: bool,
    /// Hint bar text.
    pub hint: SharedString,
    /// Open panels.
    pub panels: PanelVisibility,
    /// Where double-clicked pattern clips open, for this session.
    pub edit_patterns_in: crate::steps::PatternEditTarget,
    /// FL's "Edit patterns in > Scroll to position": a double-clicked clip
    /// opens the piano roll at the clicked time.
    pub scroll_to_position: bool,
    /// Which other channels' notes the piano roll shows faintly.
    pub ghost_notes: GhostNotes,
    /// The "Link to controller" dialog: the link being made and whether
    /// the next moved MIDI control fills it.
    pub controller_learn: studio_core::LearnState,
    /// Soft takeover and button state of each active controller link.
    pub link_motions: Vec<(studio_core::ControllerLink, studio_core::LinkMotion)>,
    /// What MIDI feedback last sent for each link with feedback on.
    pub link_feedback: Vec<crate::project_store::FeedbackMemory>,
    /// Global controller links from the settings; project links on the
    /// same control override them.
    pub global_links: Vec<studio_core::ControllerLink>,
    /// The launch slot (track and scene) the next MIDI key presses from then
    /// on, after "Learn MIDI key".
    pub launch_learn: Option<(studio_core::PlaylistTrackId, u8)>,
    /// Notes played on MIDI inputs, for "Dump score log to selected pattern".
    pub score_log: studio_project::midi::ScoreLog,
    /// The file the audio editor was last asked to open.
    pub audio_editor_file: Option<std::path::PathBuf>,
    /// The clip or channel that file came from, which a save to the project
    /// points at the new file.
    pub audio_editor_target: Option<studio_core::SampleTarget>,
    /// Counts open requests, so asking for the same file again reloads it.
    pub audio_editor_request: u64,
    /// What the pitch editor was last asked to open.
    pub pitch_editor_source: Option<PitchSource>,
    /// Counts open requests, as `audio_editor_request`.
    pub pitch_editor_request: u64,
}

/// Audio the pitch editor opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchSource {
    /// Audio file.
    pub path: std::path::PathBuf,
    /// The clip that gets the result; `None` for a file on its own.
    pub clip: Option<studio_core::ClipId>,
}

/// FL's ghost channels: the notes of the pattern's other channels drawn
/// faintly behind the edited channel's. Lasts for the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostNotes {
    /// Whether ghost notes show at all (FL: Alt+V).
    pub show: bool,
    /// Channels left out of the ghosts.
    pub hidden: std::collections::BTreeSet<ChannelId>,
    /// Bumped on every change, so views can tell cheaply.
    pub revision: u64,
}

impl Default for GhostNotes {
    fn default() -> Self {
        Self {
            show: true,
            hidden: Default::default(),
            revision: 0,
        }
    }
}

impl GhostNotes {
    /// Whether `channel`'s notes show as ghosts.
    pub fn shows(&self, channel: ChannelId) -> bool {
        self.show && !self.hidden.contains(&channel)
    }
}

/// What a recording captures, as FL's record filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordFilter {
    /// Notes played on MIDI inputs and the typing keyboard.
    pub notes: bool,
    /// Audio from the input device, into a playlist clip.
    pub audio: bool,
    /// Moves of automatable controls during song playback, into
    /// automation clips.
    pub automation: bool,
    /// Snap recorded note starts to the toolbar grid.
    pub quantize: bool,
    /// Keep each loop pass as its own take instead of merging the passes.
    /// In song mode the playlist time selection is the loop.
    pub loop_takes: bool,
    /// Song time outside which nothing recorded is kept.
    pub punch: Punch,
}

/// Where a song recording punches in and out. Only song mode punches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Punch {
    /// Keep everything recorded.
    #[default]
    Off,
    /// Keep what falls inside the playlist time selection.
    Selection,
    /// Keep what falls inside this range.
    Range(studio_core::LoopRegion),
}

impl Punch {
    /// The range to keep, given the time selection; `None` keeps all.
    pub fn range(
        &self,
        selection: Option<studio_core::LoopRegion>,
    ) -> Option<studio_core::LoopRegion> {
        match self {
            Self::Off => None,
            Self::Selection => selection,
            Self::Range(range) => Some(*range),
        }
    }
}

impl Default for RecordFilter {
    fn default() -> Self {
        Self {
            notes: true,
            audio: false,
            automation: false,
            quantize: false,
            loop_takes: false,
            punch: Punch::Off,
        }
    }
}

impl RecordFilter {
    /// Whether anything is captured at all.
    pub fn any(&self) -> bool {
        self.notes || self.audio || self.automation
    }
}

/// Requests the workspace view acts on. The state cannot raise or focus a
/// panel itself; the view does that when it hears this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceEvent {
    /// Bring this panel to the front with the focus. It is already marked
    /// visible.
    PanelShown(PanelKind),
    /// Close this panel and move the focus on. It is already marked hidden.
    PanelHidden(PanelKind),
    /// Scroll the piano roll to pattern tick `at`, centering `key` when
    /// given, as FL's "Scroll to position" and the mini preview right-click.
    RevealPianoRoll {
        /// Pattern-local tick to bring to the left edge.
        at: studio_core::Tick,
        /// Key to center vertically.
        key: Option<u8>,
    },
    /// Open the settings of this channel, as a double-click on an audio
    /// clip's title bar does in FL.
    OpenChannelSettings(studio_core::ChannelId),
    /// Open the editor of this processor as a panel under this title, or
    /// bring it to the front.
    OpenPluginEditor(studio_core::ProcessorKey, SharedString),
}
