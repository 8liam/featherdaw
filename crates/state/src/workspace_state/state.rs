//! Setters.

use gpui::{Context, Entity, SharedString};
use studio_core::{PanelKind, PatternId, PlayMode, Project, Snap};

use super::config::INITIAL_METRONOME;
use super::types::{ChannelSelection, WorkspaceState};
use crate::project_store::ProjectStore;
use crate::types::{ChangeScope, EditTool, PanelVisibility, ProjectEvent};

impl WorkspaceState {
    /// Starts on the first pattern with the first channel selected.
    pub fn new(project: &Entity<ProjectStore>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(project, |this, project, event, cx| {
            let project = project.read(cx).project();
            match event {
                ProjectEvent::Loaded => {
                    this.current_pattern = pattern_or_first(project, PatternId::default());
                    this.selected_channels = project
                        .channels
                        .iter()
                        .take(1)
                        .map(|channel| channel.id)
                        .collect();
                    this.panels = panel_visibility(project);
                }
                ProjectEvent::Changed(
                    ChangeScope::Channels | ChangeScope::All | ChangeScope::Patterns,
                ) => {
                    let current = pattern_or_first(project, this.current_pattern);
                    let previous_count = this.selected_channels.len();
                    this.selected_channels
                        .retain(|id| project.channel(*id).is_some());
                    if current == this.current_pattern
                        && previous_count == this.selected_channels.len()
                    {
                        return;
                    }
                    this.current_pattern = current;
                }
                _ => return,
            }
            cx.notify();
        })
        .detach();
        let model = project.read(cx).project();
        Self {
            project: project.clone(),
            metronome: INITIAL_METRONOME,
            record_armed: false,
            count_in: false,
            current_pattern: pattern_or_first(model, PatternId::default()),
            selected_channels: model
                .channels
                .iter()
                .take(1)
                .map(|channel| channel.id)
                .collect(),
            play_mode: PlayMode::default(),
            snap: Snap::default(),
            tool: EditTool::default(),
            typing_piano: false,
            hint: SharedString::default(),
            panels: panel_visibility(model),
        }
    }

    /// Shows another pattern.
    pub fn set_current_pattern(&mut self, pattern: PatternId, cx: &mut Context<Self>) {
        self.current_pattern = pattern_or_first(self.project.read(cx).project(), pattern);
        cx.notify();
    }

    /// Selects the following pattern, wrapping at the end.
    pub fn next_pattern(&mut self, cx: &mut Context<Self>) {
        self.step_pattern(1, cx);
    }

    /// Selects the previous pattern, wrapping at the beginning.
    pub fn prev_pattern(&mut self, cx: &mut Context<Self>) {
        self.step_pattern(-1, cx);
    }

    fn step_pattern(&mut self, delta: isize, cx: &mut Context<Self>) {
        let project = self.project.read(cx).project();
        if !project.patterns.is_empty() {
            let index = project.pattern_index(self.current_pattern).unwrap_or(0) as isize;
            let next = (index + delta).rem_euclid(project.patterns.len() as isize) as usize;
            self.current_pattern = project.patterns[next].id;
            cx.notify();
        }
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

    /// Updates the displayed metronome state.
    pub fn set_metronome(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.metronome = enabled;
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

fn pattern_or_first(project: &Project, requested: PatternId) -> PatternId {
    if project.pattern(requested).is_some() {
        requested
    } else {
        project
            .patterns
            .first()
            .map_or_else(PatternId::default, |pattern| pattern.id)
    }
}

fn panel_visibility(project: &Project) -> PanelVisibility {
    let mut panels = PanelVisibility::default();
    for panel in &project.panels.panels {
        panels.set_visible(panel.kind, panel.visible);
    }
    panels
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use studio_core::{Edit, Pattern};

    use super::*;

    #[gpui::test]
    fn selection_clamps_and_wraps_after_edits(cx: &mut TestAppContext) {
        let store = cx.new(ProjectStore::new);
        let workspace = cx.new(|cx| WorkspaceState::new(&store, cx));
        let (first, second) = store.update(cx, |store, cx| {
            let first = store.project().patterns[0].id;
            let second = store.allocate_pattern_id();
            store
                .apply(
                    Edit::AddPattern {
                        pattern: Pattern::numbered(second, 2),
                        index: 1,
                    },
                    cx,
                )
                .unwrap();
            (first, second)
        });
        workspace.update(cx, |workspace, cx| {
            workspace.set_current_pattern(PatternId(u32::MAX), cx);
            assert_eq!(workspace.current_pattern, first);
            workspace.prev_pattern(cx);
            assert_eq!(workspace.current_pattern, second);
            workspace.next_pattern(cx);
            assert_eq!(workspace.current_pattern, first);
            workspace.set_current_pattern(second, cx);
        });
        store.update(cx, |store, cx| {
            store.apply(Edit::RemovePattern { id: second }, cx).unwrap()
        });
        workspace.update(cx, |workspace, _| {
            assert_eq!(workspace.current_pattern, first)
        });
    }
}
