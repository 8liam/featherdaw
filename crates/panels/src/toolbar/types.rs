//! Toolbar view state.

use gpui::{Entity, FocusHandle, Task};
use studio_core::{PatternId, PlayMode, Snap};
use studio_state::{PanelVisibility, WorkspaceState};

use super::tempo::TempoDisplay;
use super::time_signature::TimeSignatureDisplay;
use crate::HintBar;

/// The top toolbar.
pub struct Toolbar {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) controls: ToolbarControls,
    pub(crate) tempo: Entity<TempoDisplay>,
    pub(crate) time_signature: Entity<TimeSignatureDisplay>,
    pub(crate) hint: Entity<HintBar>,
    pub(crate) position: Entity<Position>,
    pub(crate) cpu: Entity<Cpu>,
    pub(crate) playing: bool,
}

/// Workspace values that affect the toolbar layout or controls.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ToolbarControls {
    pub pattern: PatternId,
    pub mode: PlayMode,
    pub snap: Snap,
    pub metronome: bool,
    pub record_armed: bool,
    pub count_in: bool,
    pub panels: PanelVisibility,
}

impl From<&WorkspaceState> for ToolbarControls {
    fn from(workspace: &WorkspaceState) -> Self {
        Self {
            pattern: workspace.current_pattern,
            mode: workspace.play_mode,
            snap: workspace.snap,
            metronome: workspace.metronome,
            record_armed: workspace.record_armed,
            count_in: workspace.count_in,
            panels: workspace.panels,
        }
    }
}

pub(crate) struct Position;

pub(crate) struct Cpu {
    pub percent: u32,
    pub refresh: Option<Task<()>>,
}
