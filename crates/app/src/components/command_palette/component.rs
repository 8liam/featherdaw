//! Palette dialog.

use std::rc::Rc;

use gpui::component::Disableable as _;
use gpui::component::WindowExt as _;
use gpui::component::command::{Command, CommandItem, CommandState};
use gpui::component::dialog::{Cancel, DialogId};
use gpui::{
    Action as _, App, AppContext as _, FocusHandle, InteractiveElement as _, ParentElement as _,
    Styled as _, Window, div, px,
};
use studio_project::load_settings;
use studio_ui::control::{AdjustValue, LeaveControl};
use studio_ui::theme;

use super::config::*;
use crate::commands::{self, CommandInfo};
use crate::utils::rank;
use crate::{keymap, menus};

/// The commands in the order `query` ranks them.
fn ranked<'a>(list: &'a [CommandInfo], texts: &[[String; 2]], query: &str) -> Vec<&'a CommandInfo> {
    rank(
        query,
        texts
            .iter()
            .map(|wordings| wordings.each_ref().map(String::as_str)),
    )
    .into_iter()
    .map(|index| &list[index])
    .collect()
}

fn item(command: &CommandInfo, cx: &App) -> CommandItem {
    let muted = theme(cx).colors.text_muted;
    let (label, area, keys) = (
        command.label.clone(),
        command.area.clone(),
        command.shortcut.clone(),
    );
    CommandItem::new()
        .label(label.clone())
        .disabled(command.disabled)
        .child(move |_, _| {
            div()
                .flex()
                .w_full()
                .gap(px(GAP))
                .child(div().child(label.clone()))
                .child(div().text_color(muted).child(area.clone()))
                .child(div().flex_1())
                .children(keys.clone().map(|keys| div().text_color(muted).child(keys)))
        })
}

/// Opens the palette. The chosen command runs with `target` focused, where
/// panel commands find their handlers.
pub(crate) fn open(target: FocusHandle, window: &mut Window, cx: &mut App) -> DialogId {
    let recent = load_settings()
        .map(|settings| settings.recent_files)
        .unwrap_or_default();
    // The last two only make sense on a focused control.
    let skip = [
        menus::OpenCommandPalette.name(),
        LeaveControl.name(),
        AdjustValue::name_for_type(),
    ];
    let list = Rc::new(commands::commands(
        &menus::bar(&recent),
        keymap::key_bindings(),
        &skip,
    ));
    // Searchable by label then area, or area then label.
    let texts: Rc<Vec<[String; 2]>> = Rc::new(
        list.iter()
            .map(|command| {
                [
                    format!("{} {}", command.label, command.area),
                    format!("{} {}", command.area, command.label),
                ]
            })
            .collect(),
    );
    let state = cx.new(|cx| CommandState::new(window, cx));
    let palette = state.clone();
    let id = window.open_dialog(cx, move |dialog, _, cx| {
        let query = palette.read(cx).query(cx);
        let items: Vec<CommandItem> = ranked(&list, &texts, &query)
            .into_iter()
            .map(|command| item(command, cx))
            .collect();
        let (list, texts, state, target) =
            (list.clone(), texts.clone(), palette.clone(), target.clone());
        let muted = theme(cx).colors.text_muted;
        dialog.title(TITLE).w(px(WIDTH)).child(
            div()
                // Esc closes the palette even with a query typed.
                .capture_action(|_: &Cancel, window, cx| {
                    window.close_dialog(cx);
                    cx.stop_propagation();
                })
                .child(
                    Command::new(&palette)
                        .filterable(false)
                        .bordered(false)
                        .placeholder(PLACEHOLDER)
                        .max_h(px(LIST_HEIGHT))
                        .empty(move |_, _, _| div().text_color(muted).child(EMPTY))
                        .items(items)
                        .on_confirm(move |path, window, cx| {
                            let query = state.read(cx).query(cx);
                            let Some(command) =
                                ranked(&list, &texts, &query).get(path.row).copied()
                            else {
                                return;
                            };
                            let action = command.action.boxed_clone();
                            window.close_dialog(cx);
                            window.focus(&target, cx);
                            window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                        }),
                ),
        )
    });
    state.update(cx, |state, cx| state.focus(window, cx));
    id
}
