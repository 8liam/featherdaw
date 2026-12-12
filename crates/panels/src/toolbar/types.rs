//! Toolbar view state.

use std::collections::VecDeque;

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
    pub(crate) monitor: Entity<OutputMonitor>,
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
    pub typing_piano: bool,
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
            typing_piano: workspace.typing_piano,
            panels: workspace.panels,
        }
    }
}

/// What the time panel counts in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum TimeMode {
    /// Bar, step and tick.
    #[default]
    Bars,
    /// Minutes, seconds and hundredths.
    Time,
}

impl TimeMode {
    pub(crate) fn toggled(self) -> Self {
        match self {
            Self::Bars => Self::Time,
            Self::Time => Self::Bars,
        }
    }
}

/// The time panel.
pub(crate) struct Position {
    pub mode: TimeMode,
}

/// Master output peak bars.
pub(crate) struct OutputMonitor;

/// CPU readout with a short history.
pub(crate) struct Cpu {
    pub history: VecDeque<u32>,
    pub refresh: Option<Task<()>>,
}
