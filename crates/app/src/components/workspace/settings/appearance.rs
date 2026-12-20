//! The theme choice. It applies and saves at once, without Apply.

use gpui::component::{WindowExt as _, notification::Notification, select::SelectEvent};
use gpui::{Context, SharedString, Window};
use studio_core::ThemeChoice;
use studio_ui::{ThemeStatus, set_theme, theme_status};

use super::config::*;
use super::devices::make_choice;
use super::types::ThemeField;
use crate::components::workspace::types::Workspace;
use crate::utils::save_theme;

pub(super) fn theme_field(window: &mut Window, cx: &mut Context<Workspace>) -> ThemeField {
    let current = theme_status(cx).choice;
    let selected = ThemeChoice::ALL.iter().position(|theme| *theme == current);
    let labels = ThemeChoice::ALL.map(|theme| SharedString::from(theme_label(theme)));
    let choice = make_choice(labels.to_vec(), selected.unwrap_or(0), window, cx);
    let picked = cx.subscribe_in(
        &choice,
        window,
        |_, _, event: &SelectEvent<Vec<SharedString>>, window, cx| {
            let SelectEvent::Confirm(Some(label)) = event else {
                return;
            };
            let picked = ThemeChoice::ALL
                .into_iter()
                .find(|theme| theme_label(*theme) == label.as_ref());
            if let Some(theme) = picked {
                pick(theme, window, cx);
            }
        },
    );
    // The theme can also change over the control server.
    let shown = choice.clone();
    let changed = cx.observe_global_in::<ThemeStatus>(window, move |_, window, cx| {
        let label = SharedString::from(theme_label(theme_status(cx).choice));
        shown.update(cx, |choice, cx| {
            choice.set_selected_value(&label, window, cx);
        });
    });
    ThemeField {
        choice,
        _subscriptions: [picked, changed],
    }
}

/// Shows `theme` even when it cannot be saved, and says so.
fn pick(theme: ThemeChoice, window: &mut Window, cx: &mut Context<Workspace>) {
    set_theme(theme, cx);
    if let Err(error) = save_theme(theme) {
        window.push_notification(Notification::error(format!("{THEME_FAILED} {error}")), cx);
    }
}
