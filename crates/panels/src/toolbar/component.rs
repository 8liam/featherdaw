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

use super::buttons::{action_button, raised, unavailable};
use super::config::*;
use super::pattern_selector::pattern_selector;
use super::snap_selector::snap_selector;
use super::tempo::{TempoDisplay, tap_button};
use super::time_signature::TimeSignatureDisplay;
use super::transport::{record_control, transport};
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

    /// Hint panel, transport, tempo, recording buttons, time, output, CPU, then
    /// undo, redo, save and export.
    fn top_row(&self, left: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(
                div()
                    .debug_selector(|| "toolbar-hint".into())
                    .w(px(left))
                    .h_full()
                    .flex_shrink_0()
                    .rounded(px(RECESS_CORNER))
                    .overflow_hidden()
                    .child(self.hint.clone()),
            )
            .child(after(PANEL_GAP, transport(controls.mode, self.playing, cx)))
            .child(after(
                NEAR_GAP,
                raised(record_control(controls.record_armed, cx), cx),
            ))
            .child(after(NEAR_GAP, self.tempo.clone()))
            .child(after(
                WIDE_GAP,
                buttons()
                    .debug_selector(|| "toolbar-recording".into())
                    .child(raised(
                        action_button(METRONOME, controls.metronome, ToggleMetronome),
                        cx,
                    ))
                    .child(raised(unavailable(WAIT_FOR_INPUT), cx))
                    .child(raised(
                        action_button(COUNT_IN, controls.count_in, ToggleCountIn),
                        cx,
                    ))
                    .child(raised(unavailable(BLEND), cx)),
            ))
            .child(after(
                PANEL_GAP,
                cached(self.position.clone().into(), TIME_PANEL_WIDTH),
            ))
            .child(after(
                PANEL_GAP,
                cached(self.monitor.clone().into(), MONITOR_WIDTH),
            ))
            .child(after(PANEL_GAP, cached(self.cpu.clone().into(), CPU_WIDTH)))
            .child(after(
                PANEL_GAP,
                buttons()
                    .debug_selector(|| "toolbar-file".into())
                    .child(raised(action_button(UNDO, false, Undo), cx))
                    .child(raised(action_button(REDO, false, Redo), cx))
                    .child(raised(action_button(SAVE, false, Save), cx))
                    .child(raised(action_button(RENDER, false, ExportWav), cx)),
            ))
    }

    /// Menu words, time signature, tap tempo, typing keyboard, step editing,
    /// snap, pattern and the window buttons. The first parts sit in the columns
    /// of the row above.
    fn bottom_row(&self, left: f32, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.controls;
        row()
            .child(menu_bar::menu_bar(left, window, cx))
            .child(after(
                PANEL_GAP,
                div()
                    .w(px(TRANSPORT_WIDTH))
                    .child(self.time_signature.clone()),
            ))
            .child(after(NEAR_GAP, raised(tap_button(&self.tempo), cx)))
            .child(after(
                NEAR_GAP + TEMPO_WIDTH + WIDE_GAP,
                buttons()
                    .debug_selector(|| "toolbar-input".into())
                    .child(raised(
                        action_button(TYPING_KEYBOARD, controls.typing_piano, ToggleTypingPiano),
                        cx,
                    ))
                    .child(raised(unavailable(STEP_EDIT), cx))
                    .child(snap_selector(controls.snap, cx)),
            ))
            .child(after(WIDE_GAP, pattern_selector(controls.pattern, cx)))
            .child(after(
                WIDE_GAP,
                buttons()
                    .debug_selector(|| "toolbar-panels".into())
                    .child(raised(self.window_button(PLAYLIST, TogglePlaylist), cx))
                    .child(raised(
                        self.window_button(CHANNEL_RACK, ToggleChannelRack),
                        cx,
                    ))
                    .child(raised(self.window_button(PIANO_ROLL, TogglePianoRoll), cx))
                    .child(raised(self.window_button(BROWSER, ToggleBrowser), cx))
                    .child(raised(self.window_button(MIXER, ToggleMixer), cx))
                    .child(raised(
                        self.window_button(PERFORMANCE, TogglePerformance),
                        cx,
                    ))
                    .child(raised(
                        action_button(PLUGIN_PICKER, false, ShowPluginPicker),
                        cx,
                    )),
            ))
    }
}

/// One toolbar row.
fn row() -> gpui::Div {
    div()
        .h(px(ROW_HEIGHT))
        .flex()
        .flex_shrink_0()
        .items_center()
}

/// `part` of a row, `gap` after the one before it.
fn after(gap: f32, part: impl IntoElement) -> gpui::Div {
    div().flex_shrink_0().ml(px(gap)).child(part)
}

/// Raised buttons side by side.
fn buttons() -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BUTTON_GAP))
}

/// Width of the left column: all of it if the buttons leave the room.
fn left_width(viewport: f32) -> f32 {
    (viewport - 2.0 * TOOLBAR_PADDING - FIXED_WIDTH).clamp(LEFT_PANEL_MIN_WIDTH, LEFT_PANEL_WIDTH)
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
        let left = left_width(f32::from(window.viewport_size().width));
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
            .child(self.top_row(left, cx))
            .child(self.bottom_row(left, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(cx: &mut gpui::TestAppContext) -> &mut gpui::VisualTestContext {
        cx.update(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_utils::paths::isolate_config_dir();
            AppState::init_demo(cx);
        });
        cx.add_window_view(Toolbar::new).1
    }

    fn resize(width: f32, cx: &mut gpui::VisualTestContext) {
        cx.simulate_resize(gpui::size(px(width), px(800.)));
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }

    #[gpui::test]
    fn both_rows_fit_the_window_and_share_columns(cx: &mut gpui::TestAppContext) {
        let cx = open(cx);
        for width in [2000., 1440., 1260., 1200., 1100., 1000., 1440.] {
            resize(width, cx);
            let toolbar = cx.debug_bounds("studio-toolbar").unwrap();
            assert_eq!(
                toolbar.size.height,
                px(2. * ROW_HEIGHT + ROW_GAP + 2. * TOOLBAR_PADDING)
            );
            let panels = cx.debug_bounds("toolbar-panels").unwrap();
            assert_eq!(panels.size.height, px(ROW_HEIGHT));
            assert_eq!(panels.size.width, px(buttons_width(7.)));
            let file = cx.debug_bounds("toolbar-file").unwrap();
            for row in [panels, file] {
                assert!(
                    row.right() <= toolbar.right() - px(TOOLBAR_PADDING),
                    "{width}"
                );
            }
            let recording = cx.debug_bounds("toolbar-recording").unwrap();
            let input = cx.debug_bounds("toolbar-input").unwrap();
            assert_eq!(recording.left(), input.left(), "{width}");
            let hint = cx.debug_bounds("toolbar-hint").unwrap();
            let menu = cx.debug_bounds("toolbar-menu").unwrap();
            assert_eq!(hint.size, menu.size, "{width}");
            assert_eq!(hint.left(), menu.left(), "{width}");
        }
    }

    /// The menu panel, `spare` wider than its words need.
    struct Menus {
        spare: f32,
    }

    impl Render for Menus {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            menu_bar::menu_bar(menu_bar::words_width(window) + self.spare, window, cx)
        }
    }

    #[gpui::test]
    fn menus_move_into_one_button_when_the_words_do_not_fit(cx: &mut gpui::TestAppContext) {
        let cx = open(cx);
        resize(1000., cx);
        assert!(cx.debug_bounds("toolbar-menu-button").is_some());
        for (spare, shown) in [(0., "toolbar-menu-words"), (-1., "toolbar-menu-button")] {
            let (_, cx) = cx.add_window_view(|_, _| Menus { spare });
            resize(2000., cx);
            let menu = cx.debug_bounds("toolbar-menu").unwrap();
            let shown = cx.debug_bounds(shown).unwrap();
            assert!(shown.right() <= menu.right(), "{shown:?} in {menu:?}");
        }
    }

    #[test]
    fn the_left_column_shrinks_only_in_a_narrow_window() {
        assert_eq!(left_width(2000.), LEFT_PANEL_WIDTH);
        assert_eq!(left_width(1440.), LEFT_PANEL_WIDTH);
        assert_eq!(
            left_width(1000.),
            1000. - 2. * TOOLBAR_PADDING - FIXED_WIDTH
        );
        assert_eq!(left_width(100.), LEFT_PANEL_MIN_WIDTH);
    }
}
