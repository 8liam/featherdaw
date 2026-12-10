//! Toolbar view.

use gpui::{
    Action, App, AppContext as _, Context, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, Window, div, px,
};
use studio_state::actions::{
    ToggleBrowser, ToggleChannelRack, ToggleMixer, TogglePianoRoll, TogglePlaylist,
};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent};
use studio_ui::{ToolButton, theme};

use super::config::*;
use super::pattern_selector::pattern_selector;
use super::snap_selector::snap_selector;
use super::tempo::TempoDisplay;
use super::time_signature::TimeSignatureDisplay;
use super::transport::transport;
use super::types::{Cpu, Position, Toolbar, ToolbarControls};
use crate::HintBar;

mod menu;

impl Toolbar {
    /// Creates the view.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let workspace = app.workspace.clone();
        let project = app.project.clone();
        let engine = app.engine.clone();
        let controls = ToolbarControls::from(workspace.read(cx));
        let state = engine.read(cx).state();
        let playing = state.playing || state.recording.is_some();
        cx.observe(&workspace, |this, workspace, cx| {
            let controls = ToolbarControls::from(workspace.read(cx));
            if this.controls != controls {
                this.controls = controls;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&project, |_, _, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded
                    | ProjectEvent::Changed(ChangeScope::Patterns | ChangeScope::All)
            ) {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(event, EngineEvent::TransportChanged) {
                let state = engine.read(cx).state();
                let playing = state.playing || state.recording.is_some();
                if this.playing != playing {
                    this.playing = playing;
                    cx.notify();
                }
            }
        })
        .detach();
        Self {
            focus_handle: cx.focus_handle(),
            controls,
            playing,
            tempo: cx.new(TempoDisplay::new),
            time_signature: cx.new(TimeSignatureDisplay::new),
            hint: cx.new(|cx| HintBar::new(window, cx)),
            position: cx.new(Position::new),
            cpu: cx.new(Cpu::new),
        }
    }

    fn shortcut(
        &self,
        shortcut: (
            studio_core::PanelKind,
            &'static str,
            gpui::component::IconName,
        ),
        action: impl Action + Clone + 'static,
    ) -> ToolButton {
        let (panel, label, icon) = shortcut;
        ToolButton::new(label, icon, self.controls.panels.is_visible(panel))
            .tooltip(label.into())
            .on_click(move |_, window, cx| window.dispatch_action(Box::new(action.clone()), cx))
    }
}

impl Focusable for Toolbar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(cx);
        div()
            .id("studio-toolbar")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .w_full()
            .h(theme.sizes.toolbar_height)
            .flex_shrink_0()
            .flex()
            .gap_2()
            .px_2()
            .items_center()
            .overflow_x_scroll()
            .bg(theme.colors.panel_header)
            .text_color(theme.colors.text)
            .child(menu::main_menu())
            .child(
                div()
                    .max_w(px(HINT_WIDTH))
                    .min_w_0()
                    .flex_1()
                    .child(self.hint.clone()),
            )
            .child(transport(
                self.controls.mode,
                self.playing,
                self.controls.record_armed,
            ))
            .child(self.tempo.clone())
            .child(self.time_signature.clone())
            .child(
                self.position.clone().cached(
                    StyleRefinement::default()
                        .w(px(POSITION_WIDTH))
                        .h(px(POSITION_HEIGHT))
                        .flex_shrink_0(),
                ),
            )
            .child(pattern_selector(self.controls.pattern, cx))
            .child(snap_selector(self.controls.snap))
            .child(super::transport::metronome(self.controls.metronome))
            .child(super::transport::count_in(self.controls.count_in))
            .child(
                self.cpu.clone().cached(
                    StyleRefinement::default()
                        .w(px(CPU_WIDTH))
                        .h(px(CPU_HEIGHT))
                        .flex_shrink_0(),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(self.shortcut(PLAYLIST_SHORTCUT, TogglePlaylist))
                    .child(self.shortcut(PIANO_ROLL_SHORTCUT, TogglePianoRoll))
                    .child(self.shortcut(CHANNEL_RACK_SHORTCUT, ToggleChannelRack))
                    .child(self.shortcut(MIXER_SHORTCUT, ToggleMixer))
                    .child(self.shortcut(BROWSER_SHORTCUT, ToggleBrowser)),
            )
    }
}
