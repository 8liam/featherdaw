//! The "Create automation clip" and "Link to controller" entries shared by
//! every automatable control.

mod config;

use studio_core::AutomationTarget;
use studio_state::{create_automation_clip, start_controller_learn};
use studio_ui::ContextAction;

pub(crate) use config::*;

/// A right-click menu entry that automates `target`.
pub(crate) fn automation_action(label: &'static str, target: AutomationTarget) -> ContextAction {
    ContextAction::new(label, move |_, cx| {
        create_automation_clip(target, cx);
    })
}

/// A right-click menu entry that links the next moved MIDI controller to
/// `target`, as FL's "Link to controller".
pub(crate) fn link_action(target: AutomationTarget) -> ContextAction {
    ContextAction::new(LINK_CONTROLLER, move |_, cx| {
        start_controller_learn(target, cx);
    })
}
