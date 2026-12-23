//! Toolbar view.

use gpui::{
    Action, AnyView, App, AppContext as _, Context, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px,
};
use studio_state::actions::{
    ExportWav, Redo, Save, ShowPluginPicker, ToggleBrowser, ToggleChannelRack, ToggleCountIn,
    ToggleMetronome, ToggleMixer, TogglePerformance, TogglePianoRoll, TogglePlaylist,
    ToggleTypingPiano, Undo,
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
            .tip(label.into())
            .shortcut(std::rc::Rc::new(action.clone()))
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    }

    /// Menu words, recording panel, time, output, CPU, then undo, redo, save
    /// and render.
    fn top_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(menu_bar::menu_bar(cx))
            .child(
                group(cx)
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
                group(cx)
                    .child(action_button(UNDO, false, Undo))
                    .child(action_button(REDO, false, Redo))
                    .child(action_button(SAVE, false, Save))
                    .child(action_button(RENDER, false, ExportWav)),
            )
    }

    /// Hint panel, transport, tempo, snap, pattern and the window buttons.
    fn bottom_row(&self, labels: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(
                div()
                    .w(px(LEFT_PANEL_WIDTH))
                    .min_w_0()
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
            .child(group(cx).child(self.tempo.clone()))
            .child(group(cx).child(self.time_signature.clone()))
            .child(snap_selector(controls.snap, cx))
            .child(group(cx).child(pattern_selector(controls.pattern, cx)))
            .child(
                group(cx)
                    .debug_selector(|| "toolbar-panels".into())
                    .child(self.window_button(PLAYLIST, TogglePlaylist).labeled(labels))
                    .child(
                        self.window_button(CHANNEL_RACK, ToggleChannelRack)
                            .labeled(labels),
                    )
                    .child(
                        self.window_button(PIANO_ROLL, TogglePianoRoll)
                            .labeled(labels),
                    )
                    .child(self.window_button(BROWSER, ToggleBrowser).labeled(labels))
                    .child(self.window_button(MIXER, ToggleMixer).labeled(labels))
                    .child(
                        self.window_button(PERFORMANCE, TogglePerformance)
                            .labeled(labels),
                    )
                    .child(action_button(PLUGIN_PICKER, false, ShowPluginPicker).labeled(labels)),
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
pub(super) fn group(cx: &App) -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BUTTON_GAP))
        .rounded(px(RECESS_CORNER))
        .bg(theme(cx).colors.tool_face)
        .h(px(ROW_HEIGHT))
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = theme(cx);
        let colors = palette.colors;
        div()
            .id("studio-toolbar")
            .debug_selector(|| "studio-toolbar".into())
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(PANEL_LABEL)
            .track_focus(&self.focus_handle)
            .w_full()
            .h(palette.sizes.toolbar_height)
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .px(px(TOOLBAR_PADDING))
            .py(px(TOOLBAR_PADDING))
            .overflow_x_scroll()
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.top_row(cx))
            .child(self.bottom_row(labels_fit(window), cx))
    }
}

// The LCD fields use fixed digit cells. Measure the labels in the current font.
fn labels_fit(window: &Window) -> bool {
    let names = [
        PLAYLIST.2,
        CHANNEL_RACK.2,
        PIANO_ROLL.2,
        BROWSER.2,
        MIXER.2,
        PERFORMANCE.2,
        PLUGIN_PICKER.2,
    ];
    let button_step = 30. + BUTTON_GAP;
    let transport = PLAY_MODE_WIDTH + 3. * button_step;
    let tempo = 48. + 39. + 30.;
    let signature = 30. + 24. + 30.;
    let snap = button_step + SNAP_WIDTH;
    let pattern = 2. * button_step + PATTERN_WIDTH;
    let mut width = 2. * TOOLBAR_PADDING
        + LEFT_PANEL_WIDTH
        + 6. * PANEL_GAP
        + transport
        + tempo
        + signature
        + snap
        + pattern
        + 6. * BUTTON_GAP;
    for name in names {
        let run = gpui::TextRun {
            len: name.len(),
            font: window.text_style().font(),
            color: window.text_style().color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(name.into(), px(11.), &[run], None);
        width += 2. * 7. + 16. + 5. + f32::from(line.width).ceil();
    }
    window.viewport_size().width >= px(width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn panel_labels_follow_the_window(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_utils::paths::isolate_config_dir();
            AppState::init_demo(cx);
        });
        let (_, cx) = cx.add_window_view(Toolbar::new);
        for (width, labeled) in [(1600., true), (1100., false), (1000., false), (1600., true)] {
            cx.simulate_resize(gpui::size(px(width), px(800.)));
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            let toolbar = cx.debug_bounds("studio-toolbar").unwrap();
            assert_eq!(
                toolbar.size.height,
                px(2. * ROW_HEIGHT + ROW_GAP + 2. * TOOLBAR_PADDING)
            );
            let panels = cx.debug_bounds("toolbar-panels").unwrap();
            assert_eq!(panels.size.height, px(ROW_HEIGHT));
            assert!(panels.right() <= toolbar.right() - px(TOOLBAR_PADDING));
            let icons = px(7. * 30. + 6. * BUTTON_GAP);
            if labeled {
                assert!(panels.size.width > icons);
            } else {
                assert_eq!(panels.size.width, icons);
            }
        }
    }
}
