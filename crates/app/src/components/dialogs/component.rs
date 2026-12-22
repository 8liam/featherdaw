//! Dialog construction.

use std::rc::Rc;

use gpui::component::WindowExt as _;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::dialog::{DialogFooter, DialogId};
use gpui::component::input::{Input, InputState};
use gpui::{
    App, AppContext as _, Focusable as _, InteractiveElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_ui::theme;

use super::config::*;
use super::types::UnsavedChoice;
use crate::{commands, keymap, menus};

/// Lists every key binding, grouped by area, as the keymap has them, with a
/// search field above.
pub(crate) fn help(window: &mut Window, cx: &mut App) -> DialogId {
    let groups = commands::shortcut_groups(&menus::bar(&[]), &keymap::key_bindings());
    let search = cx.new(|cx| InputState::new(window, cx).placeholder(HELP_SEARCH));
    let field = search.clone();
    let id = window.open_dialog(cx, move |dialog, _, cx| {
        let colors = theme(cx).colors;
        let query = field.read(cx).value();
        let shown = commands::matching_shortcuts(&groups, &query);
        let notes = query
            .trim()
            .is_empty()
            .then(|| HELP_NOTES.iter().chain(&HELP_PLATFORM_NOTES))
            .into_iter()
            .flatten();
        let empty = shown.is_empty().then_some(HELP_NO_MATCH);
        let sections = shown.into_iter().map(|group| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .pt_2()
                        .text_color(colors.accent)
                        .child(group.area.clone()),
                )
                .children(group.rows.iter().map(|row| {
                    div()
                        .flex()
                        .child(
                            div()
                                .w(px(HELP_KEY_WIDTH))
                                .flex_none()
                                .child(row.keys.clone()),
                        )
                        .child(div().text_color(colors.text_muted).child(row.label.clone()))
                }))
        });
        dialog
            .title(HELP_TITLE)
            .w(px(HELP_WIDTH))
            .child(Input::new(&field))
            .child(
                div()
                    .id("shortcut-list")
                    .h(px(HELP_HEIGHT))
                    .overflow_y_scroll()
                    .text_sm()
                    .children(
                        notes
                            .chain(empty.as_ref())
                            .map(|note| div().text_color(colors.text_muted).child(*note)),
                    )
                    .children(sections),
            )
    });
    let focus = search.focus_handle(cx);
    window.focus(&focus, cx);
    id
}

/// Asks for a new name. `apply` runs with a name that is not empty.
/// `recolor` runs on each F2 while the dialog is open, FL's color cycle.
pub(crate) fn rename(
    title: SharedString,
    current: SharedString,
    apply: impl Fn(String, &mut App) + 'static,
    recolor: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let recolor = Rc::new(recolor);
    let input = cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(current, window, cx);
        input
    });
    let apply = Rc::new(apply);
    let commit = {
        let input = input.clone();
        Rc::new(move |cx: &mut App| {
            let name = input.read(cx).value().trim().to_owned();
            if !name.is_empty() {
                apply(name, cx);
            }
        })
    };
    let field = input.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let confirm = commit.clone();
        let click = commit.clone();
        let recolor = recolor.clone();
        dialog
            .title(title.clone())
            .child(div().child(Input::new(&field)).on_key_down(
                move |event: &gpui::KeyDownEvent, _, cx| {
                    if event.keystroke.key == RECOLOR_KEY {
                        recolor(cx);
                        cx.stop_propagation();
                    }
                },
            ))
            .on_ok(move |_, _, cx| {
                confirm(cx);
                true
            })
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("rename-cancel")
                            .label(CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("rename-apply")
                            .primary()
                            .label(RENAME)
                            .on_click(move |_, window, cx| {
                                click(cx);
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
    let focus = input.focus_handle(cx);
    window.focus(&focus, cx);
}

/// Asks what to do with unsaved changes. Cancel and Escape do not call `choose`.
pub(crate) fn unsaved(
    choose: impl Fn(UnsavedChoice, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let choose = Rc::new(choose);
    window.open_dialog(cx, move |dialog, _, _| {
        let button = |id: &'static str, label: &'static str, choice: UnsavedChoice| {
            let choose = choose.clone();
            Button::new(id).label(label).on_click(move |_, window, cx| {
                window.close_dialog(cx);
                choose(choice, window, cx);
            })
        };
        let confirm = choose.clone();
        dialog
            .title(UNSAVED_TITLE)
            .child(UNSAVED_BODY)
            .close_button(false)
            .overlay_closable(false)
            .on_ok(move |_, window, cx| {
                let confirm = confirm.clone();
                window.defer(cx, move |window, cx| {
                    confirm(UnsavedChoice::Save, window, cx);
                });
                true
            })
            .footer(
                DialogFooter::new()
                    .child(button("unsaved-discard", DISCARD, UnsavedChoice::Discard))
                    .child(
                        Button::new("unsaved-cancel")
                            .label(CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(button("unsaved-save", SAVE, UnsavedChoice::Save).primary()),
            )
    });
}
