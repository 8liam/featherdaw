//! LCD click and drag behavior.

use crate::TooltipExt as _;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, DispatchPhase, InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, canvas,
};

use super::{
    config::*,
    paint::{digits, face},
    types::Lcd,
};
use crate::control::{ValueKeys, slider};
use crate::theme::theme;

#[derive(Clone, Copy)]
struct Drag {
    origin: Pixels,
    steps: i32,
    edge: i32,
}

#[derive(Default)]
struct DisplayState {
    top: Cell<Pixels>,
    height: Cell<Pixels>,
    drag: Cell<Option<Drag>>,
}

impl RenderOnce for Lcd {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window
            .use_keyed_state(self.id.clone(), cx, |_, _| Rc::new(DisplayState::default()))
            .read(cx)
            .clone();
        let colors = theme(cx).colors;
        let (chars, text) = (self.min_chars, self.text.clone());
        let mut element = if self.flush {
            digits(chars, text, self.style, self.size, colors)
        } else {
            face(chars, text, self.style, self.size, self.face, colors)
        }
        .id(self.id);
        if let Some(tooltip) = self.tooltip {
            element = element.tip(tooltip.clone());
        }
        if let Some(label) = self.label {
            element = element.aria_label(label);
        }
        let Some(step) = self.on_step.clone().or_else(|| self.on_drag.clone()) else {
            return element;
        };
        element = slider(element, ValueKeys::steps(step), self.tab_stop, cx).aria_value(self.text);
        let down = state.clone();
        element = element.relative().cursor_ns_resize().on_mouse_down(
            MouseButton::Left,
            move |event, _, cx| {
                let fraction =
                    f32::from(event.position.y - down.top.get()) / f32::from(down.height.get());
                let edge = if fraction <= EDGE {
                    1
                } else if fraction >= 1.0 - EDGE {
                    -1
                } else {
                    0
                };
                down.drag.set(Some(Drag {
                    origin: event.position.y,
                    steps: 0,
                    edge,
                }));
                cx.stop_propagation();
            },
        );
        let move_state = state.clone();
        element.child(
            canvas(
                move |bounds, _, _| {
                    state.top.set(bounds.origin.y);
                    state.height.set(bounds.size.height);
                },
                move |_, (), window, _| {
                    let up_state = move_state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture
                            || event.pressed_button != Some(MouseButton::Left)
                        {
                            return;
                        }
                        if let Some(mut drag) = move_state.drag.get() {
                            let steps =
                                (f32::from(drag.origin - event.position.y) / DRAG_STEP) as i32;
                            if steps != drag.steps {
                                let delta = steps - drag.steps;
                                drag.steps = steps;
                                drag.edge = 0;
                                move_state.drag.set(Some(drag));
                                if let Some(change) = &self.on_drag {
                                    change(delta, window, cx);
                                }
                            }
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture
                            && event.button == MouseButton::Left
                            && let Some(drag) = up_state.drag.take()
                            && drag.edge != 0
                            && let Some(step) = &self.on_step
                        {
                            step(drag.edge, window, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_full(),
        )
    }
}
