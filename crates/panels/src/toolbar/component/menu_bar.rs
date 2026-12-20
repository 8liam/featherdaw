//! FL-style text menu: one word per top-level menu, each opening its dropdown.
//! Words and bodies come from `studio_state::menu::MAIN_MENU`, like the
//! native menu bar.

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::DropdownMenu as _,
};
use gpui::{App, IntoElement, ParentElement as _, Styled as _, div, px};
use studio_state::menu::{MAIN_MENU, ToggleState};
use studio_ui::theme;

use super::menu::fill;
use crate::toolbar::config::{LEFT_PANEL_WIDTH, RECESS_CORNER, ROW_HEIGHT};

/// The recessed panel with the menu words.
pub(crate) fn menu_bar(cx: &App) -> impl IntoElement {
    let colors = theme(cx).colors;
    div()
        .min_w(px(LEFT_PANEL_WIDTH))
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .rounded(px(RECESS_CORNER))
        .bg(colors.panel)
        .children(MAIN_MENU.iter().map(|spec| {
            let entries = spec.entries;
            Button::new(spec.label)
                .xsmall()
                .h(px(ROW_HEIGHT))
                .ghost()
                .label(spec.label)
                .dropdown_menu(move |menu, window, cx| {
                    let toggles = ToggleState::read(cx);
                    fill(menu, entries, toggles, window, cx)
                })
        }))
}
