//! Global snap: magnet toggle and the snap dropdown.

use gpui::component::{
    Sizable as _,
    button::ButtonVariants as _,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{IntoElement, ParentElement as _, Styled as _, div, px};
use studio_core::Snap;
use studio_state::{AppState, actions::ToggleSnap};
use studio_ui::{TooltipExt as _, theme};

use super::buttons::{action_button, raised};
use super::config::{
    BUTTON_CORNER, MAGNET, NEAR_GAP, SNAP_HEIGHT, SNAP_HINT, SNAP_OPTIONS, SNAP_WIDTH,
};

pub(crate) fn snap_selector(current: Snap, cx: &gpui::App) -> impl IntoElement {
    let label = SNAP_OPTIONS
        .iter()
        .find(|(snap, _)| *snap == current)
        .map_or("", |(_, label)| *label);
    let magnet = action_button(MAGNET, current != Snap::None, ToggleSnap);
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(NEAR_GAP))
        .child(raised(magnet, cx))
        .child(
            div()
                .rounded(px(BUTTON_CORNER))
                .bg(theme(cx).colors.tool_face)
                .child(
                    studio_ui::button("snap-selector")
                        .small()
                        .h(px(SNAP_HEIGHT))
                        .ghost()
                        .w(px(SNAP_WIDTH))
                        .label(label)
                        .tip(SNAP_HINT)
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| {
                            SNAP_OPTIONS.into_iter().fold(menu, |menu, (snap, label)| {
                                menu.item(
                                    PopupMenuItem::new(label).checked(snap == current).on_click(
                                        move |_, _, cx| {
                                            let workspace = AppState::global(cx).workspace.clone();
                                            workspace.update(cx, |workspace, cx| {
                                                workspace.set_snap(snap, cx)
                                            });
                                        },
                                    ),
                                )
                            })
                        }),
                ),
        )
}
