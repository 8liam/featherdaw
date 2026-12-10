//! Piano roll toolbar menus.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{IntoElement, SharedString, Styled as _, WeakEntity, px};

use super::config::*;
use super::scale::ScaleKind;
use super::view::PianoView;
use crate::shared::{actions::Command, types::Editor};

fn item(
    label: impl Into<SharedString>,
    checked: bool,
    editor: &WeakEntity<Editor>,
    command: Command,
) -> PopupMenuItem {
    let editor = editor.clone();
    PopupMenuItem::new(label)
        .checked(checked)
        .on_click(move |_, window, cx| {
            let _ = editor.update(cx, |editor, cx| editor.command(command, window, cx));
        })
}

/// Toggles ghost notes.
pub(crate) fn ghost_toggle(view: PianoView, editor: WeakEntity<Editor>) -> impl IntoElement {
    Button::new(GHOST_BUTTON_ID)
        .small()
        .label(GHOST_LABEL)
        .tooltip(GHOST_TOOLTIP)
        .selected(view.ghosts)
        .on_click(move |_, window, cx| {
            let _ = editor.update(cx, |editor, cx| editor.command(Command::Ghosts, window, cx));
        })
}

/// Scale type, root and snap toggle.
pub(crate) fn scale_menu(view: PianoView, editor: WeakEntity<Editor>) -> impl IntoElement {
    Button::new(SCALE_MENU_ID)
        .small()
        .w(px(MENU_WIDTH))
        .label(view.scale.label())
        .tooltip(SCALE_TOOLTIP)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, window, cx| {
            let menu = ScaleKind::ALL
                .into_iter()
                .fold(menu.label(SCALE_PREFIX), |menu, kind| {
                    menu.item(item(
                        kind.label(),
                        view.scale.kind == kind,
                        &editor,
                        Command::ScaleKind(kind),
                    ))
                });
            let roots = editor.clone();
            menu.submenu(ROOT_PREFIX, window, cx, move |menu, _, _| {
                (0..KEYS_PER_OCTAVE).fold(menu, |menu, root| {
                    menu.item(item(
                        NOTE_NAMES[usize::from(root)],
                        view.scale.root == root,
                        &roots,
                        Command::ScaleRoot(root),
                    ))
                })
            })
            .separator()
            .item(item(
                SCALE_SNAP,
                view.snap_to_scale,
                &editor,
                Command::ScaleSnap,
            ))
        })
}
