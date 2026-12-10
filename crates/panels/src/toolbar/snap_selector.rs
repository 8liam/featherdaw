//! Global snap: magnet toggle and the snap dropdown.

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{IntoElement, ParentElement as _, Styled as _, div, px};
use studio_core::Snap;
use studio_state::{AppState, actions::ToggleSnap};

use super::buttons::action_button;
use super::config::{BUTTON_GAP, MAGNET, SNAP_HINT, SNAP_OPTIONS, SNAP_WIDTH};

pub(crate) fn snap_selector(current: Snap) -> impl IntoElement {
    let label = SNAP_OPTIONS
        .iter()
        .find(|(snap, _)| *snap == current)
        .map_or("", |(_, label)| *label);
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(BUTTON_GAP))
        .child(action_button(MAGNET, current != Snap::None, ToggleSnap))
        .child(
            Button::new("snap-selector")
                .small()
                .ghost()
                .w(px(SNAP_WIDTH))
                .label(label)
                .tooltip(SNAP_HINT)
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
                }),
        )
}
