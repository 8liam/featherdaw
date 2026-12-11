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
    /// Whether recording from a stop starts with a count-in.
    pub count_in: bool,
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
    /// The value the next moved MIDI controller links to, after "Link to
    /// controller".
    pub controller_learn: Option<studio_core::AutomationTarget>,
    /// Notes played on MIDI inputs, for "Dump score log to selected pattern".
    pub score_log: studio_project::midi::ScoreLog,
}

/// Requests the workspace view acts on. The state cannot raise or focus a
/// panel itself; the view does that when it hears this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceEvent {
    /// Bring this panel to the front with the focus. It is already marked
    /// visible.
    PanelShown(PanelKind),
    /// Close this panel and move the focus on. It is already marked hidden.
    PanelHidden(PanelKind),
}
