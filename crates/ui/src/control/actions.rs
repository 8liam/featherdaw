//! Actions and key bindings.

use gpui::{Action, KeyBinding, NoAction};

use super::config::{IN_BUTTON, IN_CONTROL, IN_PRESSED_BY_SPACE, IN_SLIDER};

gpui::actions!(
    control,
    [
        /// Focus the control after this one.
        FocusNextControl,
        /// Focus the control before this one.
        FocusPreviousControl,
        /// Give the focus back to the panel around the control.
        LeaveControl
    ]
);

/// Changes the value of the focused knob, fader or number field. The sign is
/// the direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = control, no_json)]
pub enum AdjustValue {
    Step(i8),
    Fine(i8),
    Coarse(i8),
    Reset,
}

/// Bindings of the `Control` and `Slider` contexts. They sit deeper than any
/// panel, so a focused control keeps its keys from the panel's shortcuts.
pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    let mut bindings = vec![
        KeyBinding::new("tab", FocusNextControl, IN_CONTROL),
        KeyBinding::new("shift-tab", FocusPreviousControl, IN_CONTROL),
        KeyBinding::new("escape", LeaveControl, IN_CONTROL),
        KeyBinding::new("up", AdjustValue::Step(1), IN_SLIDER),
        KeyBinding::new("right", AdjustValue::Step(1), IN_SLIDER),
        KeyBinding::new("down", AdjustValue::Step(-1), IN_SLIDER),
        KeyBinding::new("left", AdjustValue::Step(-1), IN_SLIDER),
        KeyBinding::new("shift-up", AdjustValue::Fine(1), IN_SLIDER),
        KeyBinding::new("shift-right", AdjustValue::Fine(1), IN_SLIDER),
        KeyBinding::new("shift-down", AdjustValue::Fine(-1), IN_SLIDER),
        KeyBinding::new("shift-left", AdjustValue::Fine(-1), IN_SLIDER),
        KeyBinding::new("pageup", AdjustValue::Coarse(1), IN_SLIDER),
        KeyBinding::new("pagedown", AdjustValue::Coarse(-1), IN_SLIDER),
        KeyBinding::new("home", AdjustValue::Reset, IN_SLIDER),
    ];
    // gpui presses the focused element on Enter and Space, unless a binding
    // such as Play takes the key first.
    bindings.extend([
        KeyBinding::new("enter", NoAction, IN_BUTTON),
        KeyBinding::new("space", NoAction, IN_PRESSED_BY_SPACE),
    ]);
    bindings
}
