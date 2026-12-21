//! Envelope editor view: a canvas of points plus segment shape buttons.

use std::cell::Cell;
use std::rc::Rc;

use gpui::component::WindowExt as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use studio_core::{
    AutomationField, AutomationId, AutomationPoint, CurveShape, Edit, Tick, TimeSignature,
    ticks_per_bar, time::SnapRound,
};
use studio_state::{AppState, ProjectEvent};
use studio_ui::ControlExt as _;
use studio_ui::theme;

use super::config::*;
use super::model::{self, Frame};
use super::paint::paint;
use super::types::{AutomationEditor, Gesture};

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

    fn new(id: AutomationId, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            id,
            working: None,
            gesture: None,
            selected: None,
            span: None,
            bounds: Rc::new(Cell::new(Bounds::default())),
            _subscription: cx.subscribe(&project, |_, _, event, cx| {
                if !matches!(event, ProjectEvent::Saved) {
                    cx.notify();
                }
            }),
        }
    }

    /// The saved points, or the ones being dragged.
    fn points(&self, cx: &App) -> Option<Vec<AutomationPoint>> {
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

    fn frame(&self, points: &[AutomationPoint], cx: &App) -> Frame {
        let bounds = self.bounds.get();
        let signature = Self::signature(cx);
        let min = ticks_per_bar(signature).0 * MIN_BARS;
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

    fn snapped(tick: f64, free: bool, cx: &App) -> Tick {
        let tick = Tick(tick.max(0.0).round() as u64);
        if free {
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

    fn left_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(mut points) = self.points(cx) else {
            return;
        };
        let frame = self.frame(&points, cx);
        let (x, y) = self.local(event.position);
        self.span = Some(frame.span);
        let gesture = if let Some(index) = model::hit_point(&points, frame, x, y, HIT_RADIUS) {
            Gesture::Point(index)
        } else if let Some(index) = model::hit_handle(&points, frame, x, y, HIT_RADIUS) {
            Gesture::Tension {
                index,
                start_y: y,
                start: points[index].tension,
            }
        } else {
            let time = Self::snapped(frame.tick(x), event.modifiers.alt, cx);
            Gesture::Point(model::insert(&mut points, time, frame.value(y)))
        };
        let (Gesture::Point(index) | Gesture::Tension { index, .. }) = gesture;
        self.selected = Some(index);
        self.gesture = Some(gesture);
        self.working = Some(points);
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let (Some(gesture), Some(mut points)) = (self.gesture, self.working.take()) else {
            return;
        };
        let frame = self.frame(&points, cx);
        let (x, y) = self.local(event.position);
        match gesture {
            Gesture::Point(index) => {
                let time = Self::snapped(frame.tick(x), event.modifiers.alt, cx);
                model::move_point(&mut points, index, time, frame.value(y));
            }
            Gesture::Tension {
                index,
                start_y,
                start,
            } => {
                // Dragging down bends a rising curve toward its start value.
                let rising = match (points.get(index), points.get(index + 1)) {
                    (Some(point), Some(next)) => next.value >= point.value,
                    _ => true,
                };
                let sign = if rising { 1.0 } else { -1.0 };
                if let Some(point) = points.get_mut(index) {
                    point.tension =
                        (start + (y - start_y) * TENSION_PER_PIXEL * sign).clamp(-1.0, 1.0);
                }
            }
        }
        self.working = Some(points);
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
        if let Some(index) = model::hit_point(&points, frame, x, y, HIT_RADIUS)
            && model::remove(&mut points, index)
        {
            self.selected = None;
            self.commit(points, cx);
        }
    }

    fn set_shape(&mut self, shape: CurveShape, cx: &mut Context<Self>) {
        let (Some(index), Some(mut points)) = (self.selected, self.points(cx)) else {
            return;
        };
        if let Some(point) = points.get_mut(index) {
            point.shape = shape;
            self.commit(points, cx);
        }
    }

    fn commit(&mut self, points: Vec<AutomationPoint>, cx: &mut Context<Self>) {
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let Some(points) = self.points(cx) else {
            return div()
                .text_sm()
                .text_color(colors.text_muted)
                .child(REMOVED)
                .into_any_element();
        };
        let selected = self.selected.filter(|index| *index < points.len());
        let frame = self.frame(&points, cx);
        let signature = Self::signature(cx);
        let shared = self.bounds.clone();
        let shape = selected
            .and_then(|index| points.get(index))
            .map(|point| point.shape);
        let buttons = SHAPES.iter().enumerate().map(|(index, (option, label))| {
            let option = *option;
            div()
                .id((SHAPE_ID, index))
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .text_xs()
                .control(Role::Button, cx)
                .aria_label(*label)
                .aria_toggled((shape == Some(option)).into())
                .bg(if shape == Some(option) {
                    colors.accent
                } else {
                    colors.panel
                })
                .when(shape == Some(option), |this| this.text_color(colors.border))
                .on_click(cx.listener(move |editor, _, _, cx| editor.set_shape(option, cx)))
                .child(*label)
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xs().text_color(colors.text_muted).child(HELP))
            .child(
                div()
                    .id(CANVAS_ID)
                    .h(px(CANVAS_HEIGHT))
                    .w_full()
                    .border_1()
                    .border_color(colors.border)
                    .cursor_crosshair()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|editor, event, _, cx| {
                            cx.stop_propagation();
                            editor.left_down(event, cx);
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
                        cx.listener(|editor, event, _, cx| {
                            editor.left_up(event, cx);
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|editor, event, _, cx| {
                            editor.left_up(event, cx);
                        }),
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
                                paint(bounds, &points, frame, signature, selected, colors, window);
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().child(SHAPE_LABEL))
                    .children(buttons)
                    .when(selected.is_none(), |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(colors.text_muted)
                                .child(NO_SELECTION),
                        )
                    }),
            )
            .into_any_element()
    }
}
