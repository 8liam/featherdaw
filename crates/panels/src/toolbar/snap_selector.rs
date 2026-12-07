//! Snap grid control.

use gpui::component::{
    Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{IntoElement, Styled as _, px};
use studio_core::Snap;
use studio_state::AppState;

use super::config::{SNAP_OPTIONS, SNAP_WIDTH};

pub(crate) fn snap_selector(current: Snap) -> impl IntoElement {
    let label = SNAP_OPTIONS
        .iter()
        .find(|(snap, _)| *snap == current)
        .map_or("", |(_, label)| *label);
    Button::new("snap-selector")
        .small()
        .w(px(SNAP_WIDTH))
        .label(format!("Snap {label}"))
        .tooltip("Snap grid")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            SNAP_OPTIONS.into_iter().fold(menu, |menu, (snap, label)| {
                menu.item(PopupMenuItem::new(label).checked(snap == current).on_click(
                    move |_, _, cx| {
                        let workspace = AppState::global(cx).workspace.clone();
                        workspace.update(cx, |workspace, cx| workspace.set_snap(snap, cx));
                    },
                ))
            })
        })
}
