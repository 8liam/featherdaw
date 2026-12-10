//! Toolbar view.

use gpui::{
    Action, AnyView, App, AppContext as _, Context, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px,
};
use studio_state::actions::{
    ExportWav, Save, ToggleBrowser, ToggleChannelRack, ToggleCountIn, ToggleMetronome, ToggleMixer,
    TogglePianoRoll, TogglePlaylist, ToggleTypingPiano, Undo,
};
use studio_state::{AppState, ChangeScope, EngineEvent, ProjectEvent};
use studio_ui::{ToolButton, theme};

use super::buttons::{action_button, unavailable};
use super::config::*;
use super::pattern_selector::pattern_selector;
use super::snap_selector::snap_selector;
use super::tempo::TempoDisplay;
use super::time_signature::TimeSignatureDisplay;
use super::transport::transport;
use super::types::{Cpu, OutputMonitor, Position, Toolbar, ToolbarControls};
use crate::HintBar;

// The text menu in `menu_bar` replaces the compact menu button. `menu.rs` is
// being rewritten into a shared menu definition that `menu_bar` will read.
#[expect(
    dead_code,
    reason = "replaced by menu_bar until the shared menu definition lands"
)]
mod menu;
mod menu_bar;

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
            monitor: cx.new(OutputMonitor::new),
            cpu: cx.new(Cpu::new),
        }
    }

    fn window_button(&self, spec: WindowSpec, action: impl Action + Clone + 'static) -> ToolButton {
        let (panel, icon, label) = spec;
        ToolButton::new(label, icon, self.controls.panels.is_visible(panel))
            .tooltip(label.into())
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    }

    /// Menu words, recording panel, time, output, CPU, then undo, save and render.
    fn top_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(menu_bar::menu_bar(cx))
            .child(
                group()
                    .child(action_button(
                        METRONOME,
                        controls.metronome,
                        ToggleMetronome,
                    ))
                    .child(unavailable(WAIT_FOR_INPUT))
                    .child(action_button(COUNT_IN, controls.count_in, ToggleCountIn))
                    .child(unavailable(STEP_EDIT))
                    .child(unavailable(BLEND))
                    .child(action_button(
                        TYPING_KEYBOARD,
                        controls.typing_piano,
                        ToggleTypingPiano,
                    )),
            )
            .child(cached(self.position.clone().into(), TIME_PANEL_WIDTH))
            .child(cached(self.monitor.clone().into(), MONITOR_WIDTH))
            .child(cached(self.cpu.clone().into(), CPU_WIDTH))
            .child(
                group()
                    .child(action_button(UNDO, false, Undo))
                    .child(action_button(SAVE, false, Save))
                    .child(action_button(RENDER, false, ExportWav)),
            )
    }

    /// Hint panel, transport, tempo, snap, pattern and the window buttons.
    fn bottom_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(
                div()
                    .w(px(LEFT_PANEL_WIDTH))
                    .flex_shrink_0()
                    .rounded(px(RECESS_CORNER))
                    .overflow_hidden()
                    .child(self.hint.clone()),
            )
            .child(transport(
                controls.mode,
                self.playing,
                controls.record_armed,
                cx,
            ))
            .child(
                group()
                    .child(self.tempo.clone())
                    .child(self.time_signature.clone()),
            )
            .child(snap_selector(controls.snap))
            .child(pattern_selector(controls.pattern, cx))
            .child(
                group()
                    .child(self.window_button(PLAYLIST, TogglePlaylist))
                    .child(self.window_button(CHANNEL_RACK, ToggleChannelRack))
                    .child(self.window_button(PIANO_ROLL, TogglePianoRoll))
                    .child(self.window_button(BROWSER, ToggleBrowser))
                    .child(self.window_button(MIXER, ToggleMixer))
                    .child(unavailable(PLUGIN_PICKER)),
            )
    }
}

/// One toolbar row.
fn row() -> gpui::Div {
    div()
        .h(px(ROW_HEIGHT))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(PANEL_GAP))
}

/// Buttons packed together inside a row.
fn group() -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BUTTON_GAP))
}

/// A live readout that re-renders without the rest of the toolbar.
fn cached(view: AnyView, width: f32) -> impl IntoElement {
    view.cached(
        StyleRefinement::default()
            .w(px(width))
            .h(px(ROW_HEIGHT))
            .flex_shrink_0(),
    )
}

impl Focusable for Toolbar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .id("studio-toolbar")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .w_full()
            .h(px(TOOLBAR_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .px(px(PANEL_GAP))
            .py(px(TOOLBAR_PADDING))
            .overflow_x_scroll()
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.top_row(cx))
            .child(self.bottom_row(cx))
    }
}
