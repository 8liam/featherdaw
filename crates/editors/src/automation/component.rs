//! Envelope editor view: a canvas of points plus the tool rows.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::component::WindowExt as _;
use gpui::{
    App, AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use studio_core::{
    AutomationField, AutomationId, AutomationPoint, Edit, Tick, TimeSignature, ticks_per_bar,
    time::SnapRound,
};
use studio_state::{AppState, ProjectEvent};
use studio_ui::theme;

use super::config::*;
use super::model::{self, Frame};
use super::paint::{Overlay, paint};
use super::types::{AutomationEditor, Gesture, LfoTool};

impl AutomationEditor {
    /// Opens a dialog that edits the envelope of `id`.
    pub fn open(id: AutomationId, window: &mut Window, cx: &mut App) {
        let title = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .automation(id)
            .map(|automation| automation.name.clone())
            .unwrap_or_default();
        let editor = cx.new(|cx| Self::new(id, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .w(px(WIDTH))
                .child(editor.clone())
        });
    }

    pub(super) fn new(id: AutomationId, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            id,
            working: None,
            gesture: None,
            selected: BTreeSet::new(),
            span: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
            snap: true,
            cursor: Tick::ZERO,
            clipboard: Vec::new(),
            lfo: LfoTool::default(),
            focus: cx.focus_handle().tab_stop(true),
            _subscription: cx.subscribe(&project, |_, _, event, cx| {
                if !matches!(event, ProjectEvent::Saved) {
                    cx.notify();
                }
            }),
        }
    }

    /// The saved points, or the ones being dragged.
    pub(super) fn points(&self, cx: &App) -> Option<Vec<AutomationPoint>> {
        if let Some(points) = &self.working {
            return Some(points.clone());
        }
        let project = AppState::global(cx).project.read(cx).project();
        Some(project.automation(self.id)?.points.clone())
    }

    fn signature(cx: &App) -> TimeSignature {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .time_signature
    }

    /// Ticks in a bar of the song's signature.
    pub(super) fn bar(cx: &App) -> u64 {
        ticks_per_bar(Self::signature(cx)).0
    }

    fn frame(&self, points: &[AutomationPoint], cx: &App) -> Frame {
        let bounds = self.bounds.get();
        let min = Self::bar(cx) * MIN_BARS;
        Frame {
            span: self
                .span
                .unwrap_or_else(|| model::span_for(points, min, TAIL_SHARE)),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        }
    }

    /// Canvas-relative position of a window position.
    fn local(&self, position: gpui::Point<gpui::Pixels>) -> (f32, f32) {
        let origin = self.bounds.get().origin;
        (
            f32::from(position.x - origin.x),
            f32::from(position.y - origin.y),
        )
    }

    /// A tick on the step grid when snap is on; Cmd or Ctrl inverts it.
    fn snapped(&self, tick: f64, invert: bool, cx: &App) -> Tick {
        let tick = Tick(tick.max(0.0).round() as u64);
        if self.snap == invert {
            return tick;
        }
        let project = AppState::global(cx).project.read(cx).project();
        crate::shared::snap::snap_tick(
            tick,
            studio_core::Snap::Step,
            project.time_signature,
            SnapRound::Nearest,
        )
    }

    fn left_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(mut points) = self.points(cx) else {
            return;
        };
        let frame = self.frame(&points, cx);
        let (x, y) = self.local(event.position);
        let invert = event.modifiers.secondary(cx);
        self.span = Some(frame.span);
        self.cursor = self.snapped(frame.tick(x), invert, cx);
        let modifiers = event.modifiers;
        let gesture = if let Some(index) = model::hit_point(&points, frame, x, y, HIT_RADIUS) {
            if modifiers.shift {
                if !self.selected.remove(&index) {
                    self.selected.insert(index);
                }
                cx.notify();
                return;
            }
            if !self.selected.contains(&index) {
                self.selected = BTreeSet::from([index]);
            }
            if modifiers.alt {
                Gesture::Scale {
                    start_y: y,
                    origin: points.clone(),
                }
            } else {
                Gesture::Move {
                    anchor: index,
                    origin: points.clone(),
                }
            }
        } else if let Some(index) = model::hit_handle(&points, frame, x, y, HIT_RADIUS) {
            self.selected = BTreeSet::from([index]);
            Gesture::Tension {
                index,
                start_y: y,
                start: points[index].tension,
            }
        } else if modifiers.shift {
            Gesture::Select {
                from: (x, y),
                to: (x, y),
            }
        } else {
            let index = model::insert(&mut points, self.cursor, frame.value(y));
            self.selected = BTreeSet::from([index]);
            Gesture::Move {
                anchor: index,
                origin: points.clone(),
            }
        };
        self.gesture = Some(gesture);
        self.working = Some(points);
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let (Some(mut gesture), Some(points)) = (self.gesture.take(), self.working.clone()) else {
            return;
        };
        let frame = {
            let bounds = self.bounds.get();
            Frame {
                span: self.span.unwrap_or_default(),
                width: f32::from(bounds.size.width),
                height: f32::from(bounds.size.height),
            }
        };
        let (x, y) = self.local(event.position);
        let next = match &mut gesture {
            Gesture::Move { anchor, origin } => {
                let Some(grabbed) = origin.get(*anchor).copied() else {
                    self.gesture = Some(gesture);
                    return;
                };
                let time = self.snapped(frame.tick(x), event.modifiers.secondary(cx), cx);
                let dt = time.0 as i64 - grabbed.time.0 as i64;
                let dv = frame.value(y) - grabbed.value;
                model::move_selection(origin, &self.selected, dt, dv)
            }
            Gesture::Scale { start_y, origin } => {
                let factor = 1.0 + (*start_y - y) * SCALE_PER_PIXEL;
                model::scale_selection(origin, &self.selected, factor)
            }
            Gesture::Tension {
                index,
                start_y,
                start,
            } => {
                let mut points = points;
                // Dragging down bends a rising curve toward its start value.
                let rising = match (points.get(*index), points.get(*index + 1)) {
                    (Some(point), Some(next)) => next.value >= point.value,
                    _ => true,
                };
                let sign = if rising { 1.0 } else { -1.0 };
                if let Some(point) = points.get_mut(*index) {
                    point.tension =
                        (*start + (y - *start_y) * TENSION_PER_PIXEL * sign).clamp(-1.0, 1.0);
                }
                points
            }
            Gesture::Select { from, to } => {
                *to = (x, y);
                self.selected = model::in_box(&points, frame, *from, *to);
                points
            }
        };
        self.gesture = Some(gesture);
        self.working = Some(next);
        cx.notify();
    }

    fn left_up(&mut self, _: &MouseUpEvent, cx: &mut Context<Self>) {
        self.gesture = None;
        self.span = None;
        if let Some(points) = self.working.take() {
            self.commit(points, cx);
        }
        cx.notify();
    }

    fn right_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(mut points) = self.points(cx) else {
            return;
        };
        let frame = self.frame(&points, cx);
        let (x, y) = self.local(event.position);
        let Some(index) = model::hit_point(&points, frame, x, y, HIT_RADIUS) else {
            return;
        };
        let doomed = if self.selected.contains(&index) {
            self.selected.clone()
        } else {
            BTreeSet::from([index])
        };
        if model::remove_selection(&mut points, &doomed) {
            self.selected.clear();
            self.commit(points, cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let command = event.keystroke.modifiers.secondary(cx);
        match key {
            _ if DELETE_KEYS.contains(&key) => self.delete_selection(cx),
            COPY_KEY if command => self.copy(cx),
            PASTE_KEY if command => self.paste(cx),
            SELECT_ALL_KEY if command => {
                let count = self.points(cx).map_or(0, |points| points.len());
                self.selected = (0..count).collect();
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Saves `points` as one undo step. Unchanged points save nothing.
    pub(super) fn commit(&mut self, points: Vec<AutomationPoint>, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let (project, workspace) = (app.project.clone(), app.workspace.clone());
        let unchanged = project
            .read(cx)
            .project()
            .automation(self.id)
            .is_none_or(|automation| automation.points == points);
        if unchanged {
            return;
        }
        let edit = Edit::SetAutomation {
            id: self.id,
            field: AutomationField::Points(points),
        };
        if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
            workspace.update(cx, |state, cx| state.set_hint(error.to_string(), cx));
        }
    }
}

impl Render for AutomationEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let Some(points) = self.points(cx) else {
            return div()
                .text_sm()
                .text_color(colors.text_muted)
                .child(REMOVED)
                .into_any_element();
        };
        self.selected.retain(|index| *index < points.len());
        let frame = self.frame(&points, cx);
        let signature = Self::signature(cx);
        let shared = self.bounds.clone();
        let overlay = Overlay {
            selected: self.selected.clone(),
            select_box: match self.gesture {
                Some(Gesture::Select { from, to }) => Some((from, to)),
                _ => None,
            },
            cursor: self.cursor,
        };
        let canvas_area = div()
            .id(CANVAS_ID)
            .role(Role::Group)
            .aria_label(CANVAS_NAME)
            .track_focus(&self.focus)
            .h(px(CANVAS_HEIGHT))
            .w_full()
            .border_1()
            .border_color(if self.focus.is_focused(window) {
                colors.accent
            } else {
                colors.border
            })
            .cursor_crosshair()
            .on_key_down(cx.listener(|editor, event, _, cx| editor.key_down(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|editor, event, window, cx| {
                    cx.stop_propagation();
                    editor.left_down(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|editor, event, _, cx| {
                    cx.stop_propagation();
                    editor.right_down(event, cx);
                }),
            )
            .on_mouse_move(cx.listener(|editor, event, _, cx| editor.drag(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|editor, event, _, cx| editor.left_up(event, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|editor, event, _, cx| editor.left_up(event, cx)),
            )
            .child(
                canvas(
                    move |bounds, _, _| shared.set(bounds),
                    move |bounds, (), window, _| {
                        let frame = Frame {
                            width: f32::from(bounds.size.width),
                            height: f32::from(bounds.size.height),
                            ..frame
                        };
                        paint(bounds, &points, frame, signature, &overlay, colors, window);
                    },
                )
                .size_full(),
            );
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xs().text_color(colors.text_muted).child(HELP))
            .child(self.target_row(cx))
            .child(canvas_area)
            .child(self.shape_row(cx))
            .child(self.tool_row(cx))
            .child(self.lfo_row(cx))
            .into_any_element()
    }
}
