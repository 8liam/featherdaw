//! Piano roll toolbar menus.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui::{IntoElement, SharedString, Styled as _, WeakEntity, px};

use super::chord::ChordKind;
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

fn percent_menu(
    menu: PopupMenu,
    presets: [u8; 5],
    current: u8,
    editor: &WeakEntity<Editor>,
    command: fn(u8) -> Command,
) -> PopupMenu {
    presets.into_iter().fold(menu, |menu, value| {
        menu.item(item(
            format!("{value}%"),
            value == current,
            editor,
            command(value),
        ))
    })
}

/// Quantize and humanize on the selection, or on every note when nothing is selected.
pub(crate) fn notes_menu(view: PianoView, editor: WeakEntity<Editor>) -> impl IntoElement {
    Button::new(NOTES_MENU_ID)
        .small()
        .label(NOTES_LABEL)
        .tooltip(NOTES_TOOLTIP)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, window, cx| {
            let strength = editor.clone();
            let timing = editor.clone();
            let velocity = editor.clone();
            menu.item(item(
                format!("{QUANTIZE_ITEM} ({}%)", view.quantize_strength),
                false,
                &editor,
                Command::QuantizeNotes,
            ))
            .submenu(STRENGTH_MENU, window, cx, move |menu, _, _| {
                percent_menu(
                    menu,
                    STRENGTH_PRESETS,
                    view.quantize_strength,
                    &strength,
                    Command::QuantizeStrength,
                )
            })
            .separator()
            .item(item(HUMANIZE_ITEM, false, &editor, Command::Humanize))
            .submenu(HUMANIZE_TIMING_MENU, window, cx, move |menu, _, _| {
                percent_menu(
                    menu,
                    HUMANIZE_PRESETS,
                    view.humanize_timing,
                    &timing,
                    Command::HumanizeTiming,
                )
            })
            .submenu(HUMANIZE_VELOCITY_MENU, window, cx, move |menu, _, _| {
                percent_menu(
                    menu,
                    HUMANIZE_PRESETS,
                    view.humanize_velocity,
                    &velocity,
                    Command::HumanizeVelocity,
                )
            })
            .separator()
            .item(item(CHOP_ITEM, false, &editor, Command::Chop))
            .item(item(GLUE_ITEM, false, &editor, Command::Glue))
        })
}

/// Chord stamp shape for the Draw tool.
pub(crate) fn chord_menu(view: PianoView, editor: WeakEntity<Editor>) -> impl IntoElement {
    let label = view.chord.map_or_else(
        || CHORD_OFF.to_owned(),
        |kind| format!("{CHORD_PREFIX} {}", kind.label()),
    );
    Button::new(CHORD_MENU_ID)
        .small()
        .label(label)
        .tooltip(CHORD_TOOLTIP)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            let menu = menu.item(item(
                CHORD_NONE_ITEM,
                view.chord.is_none(),
                &editor,
                Command::Chord(None),
            ));
            ChordKind::ALL.into_iter().fold(menu, |menu, kind| {
                menu.item(item(
                    kind.label(),
                    view.chord == Some(kind),
                    &editor,
                    Command::Chord(Some(kind)),
                ))
            })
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
