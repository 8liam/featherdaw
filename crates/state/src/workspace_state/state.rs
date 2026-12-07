//! Setters.

use gpui::{Context, Entity, SharedString};
use studio_core::{PanelKind, PatternId, PlayMode, Snap};

use super::types::{ChannelSelection, WorkspaceState};
use crate::project_store::ProjectStore;
use crate::types::{EditTool, PanelVisibility};

impl WorkspaceState {
    /// Starts on the first pattern with the first channel selected.
    pub fn new(project: &Entity<ProjectStore>, cx: &mut Context<Self>) -> Self {
        let project = project.read(cx).project();
        Self {
            current_pattern: project
                .patterns
                .first()
                .map_or_else(PatternId::default, |pattern| pattern.id),
            selected_channels: project.channels.iter().take(1).map(|c| c.id).collect(),
            play_mode: PlayMode::default(),
            snap: Snap::default(),
            tool: EditTool::default(),
            typing_piano: false,
            hint: SharedString::default(),
            panels: PanelVisibility::default(),
        }
    }

    /// Shows another pattern.
    pub fn set_current_pattern(&mut self, pattern: PatternId, cx: &mut Context<Self>) {
        // STUB(D): clamp to existing patterns.
        self.current_pattern = pattern;
        cx.notify();
    }

    /// Replaces the channel selection.
    pub fn set_selected_channels(&mut self, channels: ChannelSelection, cx: &mut Context<Self>) {
        self.selected_channels = channels;
        cx.notify();
    }

    /// Switches between pattern and song playback.
    pub fn set_play_mode(&mut self, mode: PlayMode, cx: &mut Context<Self>) {
        self.play_mode = mode;
        cx.notify();
    }

    /// Changes the grid.
    pub fn set_snap(&mut self, snap: Snap, cx: &mut Context<Self>) {
        self.snap = snap;
        cx.notify();
    }

    /// Changes the editing tool.
    pub fn set_tool(&mut self, tool: EditTool, cx: &mut Context<Self>) {
        self.tool = tool;
        cx.notify();
    }

    /// Turns the typing keyboard piano on or off.
    pub fn set_typing_piano(&mut self, on: bool, cx: &mut Context<Self>) {
        self.typing_piano = on;
        cx.notify();
    }

    /// Shows a message in the hint bar.
    pub fn set_hint(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.hint = text.into();
        cx.notify();
    }

    /// Opens or closes a panel.
    pub fn set_panel_visible(&mut self, kind: PanelKind, visible: bool, cx: &mut Context<Self>) {
        self.panels.set_visible(kind, visible);
        cx.notify();
    }
}
