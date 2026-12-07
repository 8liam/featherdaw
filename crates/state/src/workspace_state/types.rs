//! Workspace state types.

use gpui::SharedString;
use smallvec::SmallVec;
use studio_core::{ChannelId, PatternId, PlayMode, Snap};

use crate::types::{EditTool, PanelVisibility};

/// Selected channels, rarely more than a handful.
pub type ChannelSelection = SmallVec<[ChannelId; 8]>;

/// UI selection and modes. Change fields through the setters so views redraw.
pub struct WorkspaceState {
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
}
