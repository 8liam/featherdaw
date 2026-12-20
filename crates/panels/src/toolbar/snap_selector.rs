//! Global snap: magnet toggle and the snap dropdown.

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{IntoElement, ParentElement as _, Styled as _, px};
use studio_core::Snap;
use studio_state::{AppState, actions::ToggleSnap};
use studio_ui::TooltipExt as _;

use super::buttons::action_button;
use super::config::{MAGNET, SNAP_HINT, SNAP_OPTIONS, SNAP_WIDTH};

pub(crate) fn snap_selector(current: Snap, cx: &gpui::App) -> impl IntoElement {
    let label = SNAP_OPTIONS
        .iter()
        .find(|(snap, _)| *snap == current)
        .map_or("", |(_, label)| *label);
    super::component::group(cx)
        .child(action_button(MAGNET, current != Snap::None, ToggleSnap))
        .child(
            Button::new("snap-selector")
                .small()
                .h(px(28.))
                .ghost()
                .w(px(SNAP_WIDTH))
                .label(label)
                .tip(SNAP_HINT)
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
