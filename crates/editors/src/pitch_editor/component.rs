//! Pitch editor view: toolbar, key grid and status line.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, CursorStyle, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use studio_state::AppState;

use super::actions::{Down, OctaveDown, OctaveUp, Redo, SelectAll, Undo, Up, file_name};
use super::config::*;
use super::paint::{GridPaint, grid_bounds};
use super::types::{DragKind, PitchEditor, View, Voice};

impl PitchEditor {
    /// An empty editor that opens what the workspace asks for.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let workspace = AppState::global(cx).workspace.clone();
        let subscription = cx.observe(&workspace, |this, workspace, cx| {
            let state = workspace.read(cx);
            if state.pitch_editor_request == this.request {
                return;
            }
            this.request = state.pitch_editor_request;
            if let Some(source) = state.pitch_editor_source.clone() {
                this.load(source, cx);
            }
        });
        let project = AppState::global(cx).project.clone();
        let edits = cx.subscribe(&project, |this, _, event, cx| {
            this.project_changed(event, cx);
        });
        Self {
            focus: cx.focus_handle(),
            voice: None,
            selection: BTreeSet::new(),
            view: View {
                start: 0.0,
                frames: 1.0,
                top: MIDDLE_KEY + ROWS_SHOWN / 2.0,
                row: ROW_HEIGHT,
            },
            drag: None,
            over_edge: false,
            grid: Rc::new(Cell::new(Bounds::default())),
            status: SharedString::default(),
            busy: false,
            request: 0,
            _subscriptions: vec![subscription, edits],
        }
    }

    /// The panel title, with the open file's name.
    pub fn panel_title(&self) -> SharedString {
        match &self.voice {
            Some(voice) => format!("{TITLE} - {}", file_name(&voice.path)).into(),
            None => TITLE.into(),
        }
    }

    fn grid(
        &self,
        voice: &Voice,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = studio_ui::theme(cx).colors;
        let marquee = self
            .drag
            .filter(|drag| drag.moved && drag.kind == DragKind::Marquee)
            .map(|drag| (drag.from, window.mouse_position()));
        let painter = GridPaint {
            doc: voice.doc.clone(),
            shifts: voice.shifts.clone(),
            loudest: voice.loudest,
            selection: self.selection.clone(),
            marquee,
            view: self.view,
            colors,
        };
        let grid = self.grid.clone();
        let stretching = matches!(self.drag, Some(drag) if matches!(drag.kind, DragKind::Edge(..)));
        let cursor = if stretching || self.over_edge {
            CursorStyle::ResizeLeftRight
        } else {
            CursorStyle::Arrow
        };
        div()
            .id(GRID_ID)
            .w_full()
            .min_h(px(GRID_MIN_HEIGHT))
            .flex_grow(1.0)
            .cursor(cursor)
            .border_1()
            .border_color(colors.border)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, window, cx| this.mouse_down(event, window, cx)),
            )
            .on_mouse_move(cx.listener(|this, event, _, cx| this.mouse_move(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_drag(cx)),
            )
            .on_scroll(cx.listener(|this, event, _, cx| this.wheel(event, cx)))
            .child(
                canvas(
                    move |bounds, _, _| grid.set(grid_bounds(bounds)),
                    move |bounds, (), window, cx| painter.paint(bounds, window, cx),
                )
                .size_full(),
            )
    }
}

impl Focusable for PitchEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PitchEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = studio_ui::theme(cx).colors;
        let root = div()
            .id(ROOT_ID)
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(TITLE)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.redo(cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .on_action(cx.listener(|this, _: &Up, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &Down, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &OctaveUp, _, cx| this.octave(true, cx)))
            .on_action(cx.listener(|this, _: &OctaveDown, _, cx| this.octave(false, cx)))
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .p(px(PADDING))
            .bg(colors.panel)
            .text_color(colors.text);
        let Some(voice) = self.voice.as_ref() else {
            let status = if self.status.is_empty() {
                EMPTY.into()
            } else {
                self.status.clone()
            };
            return root
                .child(div().text_sm().text_color(colors.text_muted).child(status))
                .into_any_element();
        };
        let grid = self.grid(voice, window, cx);
        root.child(self.toolbar(cx))
            .child(grid)
            .child(
                div()
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(self.status.clone()),
            )
            .into_any_element()
    }
}
