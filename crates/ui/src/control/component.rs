//! Makes elements reachable and usable from the keyboard.

use std::cell::Cell;
use std::rc::Rc;

use gpui::component::ElementExt as _;
use gpui::component::button::Button;
use gpui::component::tab::Tab;
use gpui::{
    AccessibleAction, App, BoxShadow, ClickEvent, Div, ElementId, FocusHandle, Hsla,
    InteractiveElement, Orientation, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled as _, Window, px,
};

use super::actions::AdjustValue;
use super::config::{
    COARSE_COUNT, COARSE_STEP, CONTROL, FINE_DIVISOR, FOCUS_LINE_WIDTH, PASSED_OVER, SLIDER,
    VALUE_STEP,
};
use crate::lcd::StepHandler;
use crate::theme::{ThemeColors, theme};

/// Keyboard support for hand-drawn controls.
pub trait ControlExt: Sized {
    /// A tab stop with a visible focus line that Enter and Space press.
    fn control(self, role: Role, cx: &App) -> Self {
        self.control_in(role, theme(cx).colors)
    }

    /// The same, for views that carry the theme's colors and no `App`.
    fn control_in(self, role: Role, colors: ThemeColors) -> Self;
}

impl ControlExt for Stateful<Div> {
    fn control_in(self, role: Role, colors: ThemeColors) -> Self {
        focusable(self, CONTROL, role, colors.focus)
    }
}

/// A tab stop whose value the arrow keys change.
pub(crate) fn slider(element: Stateful<Div>, keys: ValueKeys, cx: &App) -> Stateful<Div> {
    let (up, down) = (keys.0.clone(), keys.0.clone());
    focusable(element, SLIDER, Role::Slider, theme(cx).colors.focus)
        .aria_orientation(Orientation::Vertical)
        .on_action(move |change: &AdjustValue, window, cx| (keys.0)(*change, window, cx))
        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
            up(AdjustValue::Step(1), window, cx);
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
            down(AdjustValue::Step(-1), window, cx);
        })
}

fn focusable<E: StatefulInteractiveElement>(
    element: E,
    context: &'static str,
    role: Role,
    color: Hsla,
) -> E {
    element
        .key_context(context)
        .role(role)
        .tab_index(0)
        // A mouse press works the control and leaves the focus with the panel,
        // so the panel's keys keep working.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .focus_visible(move |style| focus_line(style, color))
}

/// A line inside the edge of the focused control. It takes no space and no
/// clipping parent can cut it off.
pub(crate) fn focus_line(style: StyleRefinement, color: Hsla) -> StyleRefinement {
    style.shadow(vec![
        BoxShadow::new(px(0.0), px(0.0), color)
            .spread_radius(px(FOCUS_LINE_WIDTH))
            .inset(),
    ])
}

/// A component button for panels and editors. Enter and Space press it there
/// too, where they would otherwise run the workspace shortcuts.
pub fn button(id: impl Into<ElementId>) -> Button {
    Button::new(id).key_context(CONTROL)
}

/// A tab for a `TabBar` that Tab reaches and Enter picks.
pub fn tab(label: impl Into<SharedString>, cx: &App) -> Tab {
    focusable(
        Tab::new().label(label),
        CONTROL,
        Role::Tab,
        theme(cx).colors.focus,
    )
}

/// Whether a control holds the keyboard focus, not a panel or a text field.
pub fn control_focused(window: &Window) -> bool {
    window
        .context_stack()
        .last()
        .is_some_and(|context| context.contains(CONTROL))
}

/// Marks an item the arrow keys did not pick. Tab passes over its controls;
/// the mouse and assistive technology still reach them.
pub fn pass_over<E: InteractiveElement>(element: E) -> E {
    element.key_context(PASSED_OVER)
}

/// Direction of the Tab key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabStep {
    Next,
    Previous,
}

/// Moves the focus to the next control in tab order.
pub fn focus_control(step: TabStep, window: &mut Window, cx: &mut App) {
    let mut first = None;
    loop {
        match step {
            TabStep::Next => window.focus_next(cx),
            TabStep::Previous => window.focus_prev(cx),
        }
        let focused = window.focused(cx);
        let passed_over = window
            .context_stack()
            .iter()
            .any(|context| context.contains(PASSED_OVER));
        if !passed_over || focused.is_none() || focused == first {
            return;
        }
        first = first.or(focused);
    }
}

/// Scrolls a picked item into view.
#[derive(Clone, Default)]
pub struct Reveal {
    scroll: ScrollHandle,
    wanted: Rc<Cell<bool>>,
}

impl Reveal {
    /// Handle for the scrolling parent's `track_scroll`.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// Scrolls to the marked item when it is drawn next.
    pub fn request(&self) {
        self.wanted.set(true);
    }

    /// Marks the picked item.
    pub fn item(&self, element: Stateful<Div>) -> Stateful<Div> {
        let Self { scroll, wanted } = self.clone();
        element.on_prepaint(move |item, window, _| {
            if !wanted.replace(false) {
                return;
            }
            let view = scroll.bounds();
            let hidden = if item.top() < view.top() {
                view.top() - item.top()
            } else {
                (view.bottom() - item.bottom()).min(px(0.0))
            };
            if hidden != px(0.0) {
                let mut offset = scroll.offset();
                offset.y += hidden;
                scroll.set_offset(offset);
                window.on_next_frame(|window, _| window.refresh());
            }
        })
    }
}

/// Moves the focus to `handle` after a mouse click. A press from the keyboard
/// keeps the focus on the control.
pub fn focus_after_click(
    event: &ClickEvent,
    handle: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    if !event.is_keyboard() {
        window.focus(handle, cx);
    }
}

/// Runs an `AdjustValue`.
type AdjustHandler = Rc<dyn Fn(AdjustValue, &mut Window, &mut App)>;

/// What the value keys do to one control.
#[derive(Clone)]
pub(crate) struct ValueKeys(AdjustHandler);

impl ValueKeys {
    /// Keys of a value from 0.0 to 1.0. `step` is the distance between two
    /// settings of a value that only takes some, or zero. `set` runs with a
    /// value that differs from `value`.
    pub(crate) fn range(
        value: f32,
        default: f32,
        step: f32,
        set: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(Rc::new(move |change, window, cx| {
            let next = adjusted(change, value, default, step);
            if next != value {
                set(next, window, cx);
            }
        }))
    }

    /// Keys of a number field that takes signed steps. It has no default.
    pub(crate) fn steps(step: StepHandler) -> Self {
        Self(Rc::new(move |change, window, cx| match change {
            AdjustValue::Step(sign) | AdjustValue::Fine(sign) => step(sign.into(), window, cx),
            AdjustValue::Coarse(sign) => step(i32::from(sign) * COARSE_COUNT, window, cx),
            AdjustValue::Reset => {}
        }))
    }
}

pub(super) fn adjusted(change: AdjustValue, value: f32, default: f32, step: f32) -> f32 {
    let (sign, distance) = match change {
        AdjustValue::Step(sign) => (sign, VALUE_STEP),
        AdjustValue::Fine(sign) => (sign, VALUE_STEP / FINE_DIVISOR),
        AdjustValue::Coarse(sign) => (sign, COARSE_STEP),
        AdjustValue::Reset => return default,
    };
    (value + f32::from(sign) * distance.max(step)).clamp(0.0, 1.0)
}
