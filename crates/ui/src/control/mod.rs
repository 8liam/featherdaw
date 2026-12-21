//! Keyboard focus, activation and value keys shared by every control.

mod actions;
mod component;
mod config;
#[cfg(test)]
mod tests;

pub(crate) use actions::key_bindings;
pub use actions::{AdjustValue, FocusNextControl, FocusPreviousControl, LeaveControl};
pub use component::{
    ControlExt, Reveal, TabStep, button, control_focused, focus_after_click, focus_control,
    pass_over, tab,
};
pub(crate) use component::{ValueKeys, focus_line, slider};
