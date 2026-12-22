//! Shared knob and fader gestures.

use std::{cell::Cell, rc::Rc};

use gpui::{
    App, DispatchPhase, ElementId, Entity, FocusHandle, InteractiveElement as _, Modifiers,
    MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use super::ValueHandler;
use crate::control::{ValueKeys, slider};
use crate::knob::config::{DETENT, DRAG_GAIN, FINE_GAIN, TAB_INDEX, WHEEL_STEP};

pub(crate) struct ValueGesture {
    active: Option<Drag>,
    pub(crate) menu_open: Rc<Cell<bool>>,
    focus: FocusHandle,
}

struct Drag {
    previous_y: Pixels,
    raw: f32,
    initial: f32,
    shown: f32,
}

impl ValueGesture {
    pub(crate) fn state(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(id, cx, |_, cx| Self {
            active: None,
            menu_open: Rc::default(),
            focus: cx.focus_handle().tab_index(TAB_INDEX).tab_stop(true),
        })
    }

    pub(crate) fn displayed(&self, value: f32) -> f32 {
        self.active.as_ref().map_or(value, |drag| drag.shown)
    }
}

#[derive(Clone)]
pub(crate) struct ValueControl {
    pub(crate) state: Entity<ValueGesture>,
    pub(crate) value: f32,
    pub(crate) default: f32,
    /// Distance between two settings of a value that only takes some, or zero.
    pub(crate) step: f32,
    pub(crate) tab_stop: bool,
    /// The wheel belongs to the page around the control.
    pub(crate) page_wheel: bool,
    pub(crate) change: Option<ValueHandler>,
    pub(crate) commit: Option<ValueHandler>,
}

impl ValueControl {
    /// Wheel, arrow keys and assistive technology: one change, committed.
    fn set(&self, value: f32, window: &mut Window, cx: &mut App) {
        if let Some(change) = &self.change {
            change(value, window, cx);
        }
        if let Some(commit) = &self.commit {
            commit(value, window, cx);
        }
    }

    /// Whether a wheel turn over the control changes its value.
    fn takes_wheel(&self, modifiers: Modifiers, window: &Window, cx: &App) -> bool {
        let held = modifiers.control || modifiers.alt || modifiers.platform;
        !self.page_wheel || held || self.state.read(cx).focus.is_focused(window)
    }

    fn keys(&self) -> ValueKeys {
        let control = self.clone();
        ValueKeys::range(
            self.value,
            self.default.clamp(0.0, 1.0),
            self.step,
            move |value, window, cx| {
                // A drag in progress owns the value.
                if control.state.read(cx).active.is_none() {
                    control.set(value, window, cx);
                }
            },
        )
    }

    pub(crate) fn bind(self, element: Stateful<gpui::Div>, cx: &App) -> Stateful<gpui::Div> {
        let element = if self.tab_stop {
            element.track_focus(&self.state.read(cx).focus)
        } else {
            element
        };
        let element = slider(element, self.keys(), self.tab_stop, cx)
            .aria_numeric_value(self.value.into())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(1.0);
        let down_state = self.state.clone();
        let change = self.change.clone();
        let commit = self.commit.clone();
        let value = self.value;
        let default = self.default.clamp(0.0, 1.0);
        element
            .cursor_ns_resize()
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                if event.modifiers.alt {
                    if let Some(change) = &change {
                        change(default, window, cx);
                    }
                    if default != value
                        && let Some(commit) = &commit
                    {
                        commit(default, window, cx);
                    }
                    return;
                }
                down_state.update(cx, |state, _| {
                    state.active = Some(Drag {
                        previous_y: event.position.y,
                        raw: value,
                        shown: value,
                        initial: value,
                    });
                });
                window.refresh();
            })
            .on_scroll(move |event, window, cx| {
                if self.state.read(cx).active.is_some()
                    || !self.takes_wheel(event.modifiers, window, cx)
                {
                    return;
                }
                let direction = f32::from(event.delta.pixel_delta(gpui::px(1.0)).y).signum();
                let next = (value + direction * WHEEL_STEP).clamp(0.0, 1.0);
                if next != value {
                    self.set(next, window, cx);
                    cx.stop_propagation();
                }
            })
    }

    pub(crate) fn watch_drag(&self, window: &mut Window) {
        let move_state = self.state.clone();
        let up_state = self.state.clone();
        let change = self.change.clone();
        let commit = self.commit.clone();
        let default = self.default.clamp(0.0, 1.0);
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let value = move_state.update(cx, |state, cx| {
                let drag = state.active.as_mut()?;
                let gain = if event.modifiers.secondary(cx) {
                    FINE_GAIN
                } else {
                    DRAG_GAIN
                };
                let delta = f32::from(drag.previous_y - event.position.y) * gain;
                drag.previous_y = event.position.y;
                drag.raw = (drag.raw + delta).clamp(0.0, 1.0);
                let next = if !event.modifiers.shift && (drag.raw - default).abs() < DETENT {
                    default
                } else {
                    drag.raw
                };
                if next == drag.shown {
                    return None;
                }
                drag.shown = next;
                Some(next)
            });
            if let Some(value) = value {
                if let Some(change) = &change {
                    change(value, window, cx);
                }
                window.refresh();
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                return;
            }
            let drag = up_state.update(cx, |state, _| state.active.take());
            if let Some(drag) = drag {
                if drag.shown != drag.initial
                    && let Some(commit) = &commit
                {
                    commit(drag.shown, window, cx);
                }
                window.refresh();
            }
        });
    }
}
