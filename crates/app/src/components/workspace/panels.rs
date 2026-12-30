//! Showing, raising, focusing and remembering panels.

use gpui::{
    AnyView, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString,
    Window,
};
use studio_core::{DEFAULT_PANELS, Edit, PanelGeometry, PanelKind, PanelLayout, Project};
use studio_panels::{ChannelRack, Mixer, Performance};
use studio_state::AppState;
use studio_ui::{FloatingPanel, FloatingPanelEvent};

use super::config::*;
use super::plugin_panels::select_channel_of;
use super::types::{Floating, PanelId, Workspace};

/// The saved geometry of a panel, or the default.
fn geometry(project: &Project, kind: PanelKind) -> Option<PanelGeometry> {
    project
        .panels
        .panels
        .iter()
        .chain(DEFAULT_PANELS.iter())
        .find(|panel| panel.kind == kind)
        .copied()
}

/// Where the controls of a floating panel come in the tab order: after the
/// toolbar, the browser and the playlist, which have no order of their own.
fn tab_order(kind: PanelKind) -> isize {
    FLOATING
        .iter()
        .rev()
        .position(|other| *other == kind)
        .map_or(0, |index| index as isize + 1)
}

impl Workspace {
    pub(super) fn build_floating(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The rack, the piano roll and the mixer draw their title in their header,
        // so their title text is empty.
        let parts: [(
            PanelKind,
            SharedString,
            AnyView,
            Option<AnyView>,
            FocusHandle,
        ); 6] = [
            (
                PanelKind::PitchEditor,
                self.pitch_editor.read(cx).panel_title(),
                self.pitch_editor.clone().into(),
                None,
                self.pitch_editor.focus_handle(cx),
            ),
            (
                PanelKind::AudioEditor,
                self.audio_editor.read(cx).panel_title(),
                self.audio_editor.clone().into(),
                None,
                self.audio_editor.focus_handle(cx),
            ),
            (
                PanelKind::ChannelRack,
                SharedString::default(),
                self.channel_rack.clone().into(),
                Some(ChannelRack::header_controls(&self.channel_rack, cx)),
                self.channel_rack.focus_handle(cx),
            ),
            (
                PanelKind::PianoRoll,
                SharedString::default(),
                self.piano_roll.clone().into(),
                Some(self.piano_roll.read(cx).header_controls()),
                self.piano_roll.focus_handle(cx),
            ),
            (
                PanelKind::Mixer,
                SharedString::default(),
                self.mixer.clone().into(),
                Some(Mixer::header_controls(&self.mixer, cx)),
                self.mixer.focus_handle(cx),
            ),
            (
                PanelKind::Performance,
                PERFORMANCE_TITLE.into(),
                self.performance.clone().into(),
                Some(Performance::header_controls(cx)),
                self.performance.focus_handle(cx),
            ),
        ];
        for (kind, title, content, header, focus) in parts {
            let project = AppState::global(cx).project.read(cx).project();
            let Some(geometry) = geometry(project, kind) else {
                continue;
            };
            let frame = cx.new(|cx| {
                let mut frame = FloatingPanel::new(title, content, geometry, cx);
                frame.set_header_controls(header, cx);
                frame.set_tab_order(tab_order(kind), cx);
                frame.set_space(self.space.clone(), cx);
                frame
            });
            let subscription =
                cx.subscribe_in(&frame, window, move |this, frame, event, window, cx| {
                    this.panel_event(kind, frame, *event, window, cx);
                });
            self._subscriptions.push(subscription);
            if kind == PanelKind::AudioEditor {
                let titled = frame.clone();
                self._subscriptions
                    .push(cx.observe(&self.audio_editor, move |_, editor, cx| {
                        let title = editor.read(cx).panel_title();
                        titled.update(cx, |frame, cx| frame.set_title(title, cx));
                    }));
            }
            if kind == PanelKind::PitchEditor {
                let titled = frame.clone();
                self._subscriptions
                    .push(cx.observe(&self.pitch_editor, move |_, editor, cx| {
                        let title = editor.read(cx).panel_title();
                        titled.update(cx, |frame, cx| frame.set_title(title, cx));
                    }));
            }
            self.floating.push(Floating {
                id: kind.into(),
                frame,
                focus,
            });
        }
    }

    fn panel_event(
        &mut self,
        kind: PanelKind,
        frame: &Entity<FloatingPanel>,
        event: FloatingPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FloatingPanelEvent::Focused => {
                self.raise(kind, cx);
                self.focus_within(kind.into(), window, cx);
            }
            FloatingPanelEvent::CloseRequested => self.set_panel(kind, false, window, cx),
            // The frame draws minimized and maximized itself; the workspace
            // raises it so a maximized panel covers the others.
            FloatingPanelEvent::StateChanged(_) => self.raise(kind, cx),
            FloatingPanelEvent::Moved(_) | FloatingPanelEvent::Resized(_) => {
                self.save_geometry(frame.read(cx).geometry(), cx);
            }
        }
    }

    /// Gives a floating panel the keyboard unless something in it has it.
    pub(super) fn focus_within(&self, id: PanelId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.floating(id).map(|panel| panel.focus.clone())
            && !focus.contains_focused(window, cx)
        {
            window.focus(&focus, cx);
        }
    }

    /// Records a finished drag in the project, as one undo step.
    pub(super) fn save_geometry(&mut self, moved: PanelGeometry, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let visible = app.workspace.read(cx).panels;
        let current = &project.read(cx).project().panels;
        let panels = DEFAULT_PANELS
            .iter()
            .filter_map(|default| geometry(project.read(cx).project(), default.kind))
            .map(|saved| {
                let panel = if saved.kind == moved.kind {
                    moved
                } else {
                    saved
                };
                PanelGeometry {
                    visible: visible.is_visible(panel.kind),
                    ..panel
                }
            })
            .collect();
        let layout = PanelLayout { panels };
        if *current == layout {
            return;
        }
        project.update(cx, |store, cx| {
            if let Err(error) = store.apply(Edit::SetPanelLayout { layout }, cx) {
                tracing::warn!(%error, "could not save the panel layout");
            }
        });
    }

    /// Moves the frames to the geometry in the project.
    pub(super) fn apply_layout(&mut self, cx: &mut Context<Self>) {
        for panel in &self.floating {
            let PanelId::Fixed(kind) = panel.id else {
                continue;
            };
            let project = AppState::global(cx).project.read(cx).project();
            if let Some(geometry) = geometry(project, kind) {
                panel
                    .frame
                    .update(cx, |frame, cx| frame.set_geometry(geometry, cx));
            }
        }
        cx.notify();
    }

    pub(super) fn floating(&self, id: impl Into<PanelId>) -> Option<&Floating> {
        let id = id.into();
        self.floating.iter().find(|panel| panel.id == id)
    }

    fn focus_of(&self, id: PanelId, cx: &Context<Self>) -> Option<FocusHandle> {
        match id {
            PanelId::Fixed(PanelKind::Playlist) => Some(self.playlist.focus_handle(cx)),
            PanelId::Fixed(PanelKind::Browser) => Some(self.browser.focus_handle(cx)),
            _ => self.floating(id).map(|panel| panel.focus.clone()),
        }
    }

    /// Everything a panel draws, its title bar included.
    fn frame_of(&self, id: PanelId, cx: &Context<Self>) -> Option<FocusHandle> {
        match id {
            PanelId::Fixed(PanelKind::Playlist) => Some(self.playlist_frame.clone()),
            PanelId::Fixed(PanelKind::Browser) => Some(self.browser.focus_handle(cx)),
            _ => self.floating(id).map(|panel| panel.frame.focus_handle(cx)),
        }
    }

    /// Gives a panel the keyboard, for its own keys.
    pub(super) fn focus_panel(
        &self,
        id: impl Into<PanelId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(focus) = self.focus_of(id.into(), cx) {
            window.focus(&focus, cx);
        }
    }

    pub(super) fn raise(&mut self, id: impl Into<PanelId>, cx: &mut Context<Self>) {
        let id = id.into();
        if self.stack.last() != Some(&id) && self.stack.contains(&id) {
            self.stack.retain(|other| *other != id);
            self.stack.push(id);
            cx.notify();
        }
    }

    fn is_shown(kind: PanelKind, cx: &Context<Self>) -> bool {
        AppState::global(cx)
            .workspace
            .read(cx)
            .panels
            .is_visible(kind)
    }

    fn is_open(&self, id: PanelId, cx: &Context<Self>) -> bool {
        match id {
            PanelId::Fixed(kind) => Self::is_shown(kind, cx),
            PanelId::Plugin(key) => self.plugin(key).is_some_and(|panel| panel.visible),
        }
    }

    /// `fixed`, then the plugin panels in the order they were opened.
    fn with_plugins<const N: usize>(&self, fixed: [PanelKind; N]) -> Vec<PanelId> {
        let plugins = self.plugins.iter().map(|panel| panel.key.into());
        fixed
            .into_iter()
            .map(PanelId::from)
            .chain(plugins)
            .collect()
    }

    /// The panel that holds the focus.
    pub(super) fn focused_panel(&self, window: &Window, cx: &Context<Self>) -> Option<PanelId> {
        self.with_plugins(PANELS).into_iter().find(|id| {
            self.is_open(*id, cx)
                && self
                    .frame_of(*id, cx)
                    .is_some_and(|frame| frame.contains_focused(window, cx))
        })
    }

    /// Opens a panel in front with the focus, or closes it.
    pub(super) fn set_panel(
        &mut self,
        kind: PanelKind,
        visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_focus = self.focused_panel(window, cx) == Some(kind.into());
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| state.set_panel_visible(kind, visible, cx));
        if visible {
            self.raise(kind, cx);
            self.focus_panel(kind, window, cx);
        } else if had_focus {
            self.focus_top(window, cx);
        }
        cx.notify();
    }

    /// Focuses the frontmost panel that is open.
    pub(super) fn focus_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let top = self
            .stack
            .iter()
            .rev()
            .copied()
            .chain([PanelKind::Playlist.into()])
            .find(|id| self.is_open(*id, cx));
        let focus = top
            .and_then(|id| self.focus_of(id, cx))
            .unwrap_or_else(|| self.focus_handle.clone());
        window.focus(&focus, cx);
    }

    /// Moves the focus from control to control, across every open panel.
    pub(super) fn step_control(
        &mut self,
        step: fn(&mut Window, &mut App),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        step(window, cx);
        if let Some(kind) = self.focused_panel(window, cx) {
            self.raise(kind, cx);
        }
    }

    /// Hands the focus from a control back to the panel around it.
    pub(super) fn leave_control(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.focused_panel(window, cx) {
            Some(kind) => self.focus_panel(kind, window, cx),
            None => self.focus_top(window, cx),
        }
    }

    /// The focused element is gone: a closed panel, or a control that is no
    /// longer drawn. The panel it was in keeps the focus when it is still open.
    pub(super) fn recover_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(around) = window.focus_lost_restore_target(cx) {
            window.focus(&around, cx);
        }
        self.leave_control(window, cx);
    }

    /// F5 to F9: close the panel when open, else open it.
    pub(super) fn toggle_panel(
        &mut self,
        kind: PanelKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = Self::is_shown(kind, cx);
        // The playlist sits behind the panels: F5 focuses it before hiding it.
        let refocus = kind == PanelKind::Playlist
            && shown
            && self.focused_panel(window, cx) != Some(kind.into());
        self.set_panel(kind, refocus || !shown, window, cx);
    }

    /// Enter: the playlist alone, then back to the panels from before.
    pub(super) fn maximize_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = AppState::global(cx).workspace.clone();
        let current = workspace.read(cx).panels;
        let (panels, restore) = match self.restore.take() {
            Some(previous) => (previous, None),
            None => (
                studio_state::PanelVisibility {
                    playlist: true,
                    channel_rack: false,
                    piano_roll: false,
                    mixer: false,
                    browser: false,
                    audio_editor: false,
                    performance: false,
                    pitch_editor: false,
                },
                Some(current),
            ),
        };
        let alone = restore.is_some();
        self.restore = restore;
        for panel in &mut self.plugins {
            panel.visible = !alone;
        }
        workspace.update(cx, |state, cx| {
            for kind in CYCLE.into_iter().chain([PanelKind::Browser]) {
                state.set_panel_visible(kind, panels.is_visible(kind), cx);
            }
        });
        window.focus(&self.playlist.focus_handle(cx), cx);
    }

    pub(super) fn close_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.focused_panel(window, cx) {
            Some(PanelId::Plugin(key)) => self.close_plugin(key, window, cx),
            Some(PanelId::Fixed(kind)) if self.floating(kind).is_some() => {
                self.set_panel(kind, false, window, cx);
            }
            Some(PanelId::Fixed(_)) | None => {}
        }
    }

    pub(super) fn close_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_plugins(window, cx);
        for kind in FLOATING {
            self.set_panel(kind, false, window, cx);
        }
        window.focus(&self.playlist.focus_handle(cx), cx);
    }

    /// Tab: focus the next open panel.
    pub(super) fn cycle_panels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cycle = self.with_plugins(CYCLE);
        let current = self
            .focused_panel(window, cx)
            .and_then(|id| cycle.iter().position(|other| *other == id));
        let start = current.map_or(0, |index| index + 1);
        let next = (0..cycle.len())
            .map(|offset| cycle[(start + offset) % cycle.len()])
            .find(|id| self.is_open(*id, cx));
        match next {
            Some(PanelId::Fixed(kind)) => self.set_panel(kind, true, window, cx),
            Some(PanelId::Plugin(key)) => {
                select_channel_of(key, cx);
                self.raise(key, cx);
                self.focus_panel(key, window, cx);
            }
            None => {}
        }
    }
}
