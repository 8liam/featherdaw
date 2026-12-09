//! The "Create automation clip" entry shared by every automatable control.

mod config;

use studio_core::AutomationTarget;
use studio_state::create_automation_clip;
use studio_ui::ContextAction;

pub(crate) use config::*;

/// A right-click menu entry that automates `target`.
pub(crate) fn automation_action(label: &'static str, target: AutomationTarget) -> ContextAction {
    ContextAction::new(label, move |_, cx| {
        create_automation_clip(target, cx);
    })
}
