//! FL-style text menu: one word per top-level menu, each opening its dropdown.
//! Words and bodies come from `studio_state::menu::MAIN_MENU`, like the
//! native menu bar. Where the words do not fit, one button holds every menu.

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::DropdownMenu as _,
};
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};
use studio_state::menu::{MAIN_MENU, ToggleState};
use studio_ui::{TooltipExt as _, theme};

use super::menu::fill;
use crate::toolbar::config::{
    MENU_BUTTON, MENU_BUTTON_HINT, MENU_WORD_GAP, MENU_WORD_PADDING, MENU_WORD_TEXT, RECESS_CORNER,
    ROW_HEIGHT,
};

/// The recessed panel with the menus, `width` wide.
pub(super) fn menu_bar(width: f32, window: &Window, cx: &App) -> impl IntoElement {
    let panel = div()
        .debug_selector(|| "toolbar-menu".into())
        .w(px(width))
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .rounded(px(RECESS_CORNER))
        .bg(theme(cx).colors.panel);
    if words_width(window) <= width {
        panel.child(words())
    } else {
        panel.child(menu_button())
    }
}

fn words() -> impl IntoElement {
    div()
        .debug_selector(|| "toolbar-menu-words".into())
        .flex()
        .flex_shrink_0()
        .gap(px(MENU_WORD_GAP))
        .children(MAIN_MENU.iter().map(|spec| {
            let entries = spec.entries;
            word(spec.label).dropdown_menu(move |menu, window, cx| {
                let toggles = ToggleState::read(cx);
                fill(menu, entries, toggles, window, cx)
            })
        }))
}

fn menu_button() -> impl IntoElement {
    div()
        .debug_selector(|| "toolbar-menu-button".into())
        .flex_shrink_0()
        .child(
            word(MENU_BUTTON)
                .dropdown_caret(true)
                .tip(MENU_BUTTON_HINT)
                .dropdown_menu(|menu, window, cx| {
                    let toggles = ToggleState::read(cx);
                    MAIN_MENU.iter().fold(menu, |menu, spec| {
                        let entries = spec.entries;
                        menu.submenu(spec.label, window, cx, move |menu, window, cx| {
                            fill(menu, entries, toggles, window, cx)
                        })
                    })
                }),
        )
}

fn word(label: &'static str) -> Button {
    studio_ui::button(label)
        .xsmall()
        .h(px(ROW_HEIGHT))
        .px(px(MENU_WORD_PADDING))
        .text_size(px(MENU_WORD_TEXT))
        .ghost()
        .label(label)
}

/// Room the words need in the font of the window.
pub(super) fn words_width(window: &Window) -> f32 {
    let style = window.text_style();
    let words: f32 = MAIN_MENU
        .iter()
        .map(|spec| {
            let run = gpui::TextRun {
                len: spec.label.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                spec.label.into(),
                px(MENU_WORD_TEXT),
                &[run],
                None,
            );
            f32::from(line.width).ceil() + 2.0 * MENU_WORD_PADDING
        })
        .sum();
    words + MENU_WORD_GAP * (MAIN_MENU.len() - 1) as f32
}
