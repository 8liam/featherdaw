//! Piano roll menu contents, shared by the menu arrow and the glyph menus.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::Button,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui::{Context, ParentElement as _, SharedString, Styled as _, WeakEntity, Window, div};
use studio_core::{Glide, NOTE_COLOR_GROUPS, NoteColor};
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, ToolButton, ToolStyle, theme};

use super::chord::ChordKind;
use super::config::*;
use super::lane_target::LaneTarget;
use super::scale::ScaleKind;
use super::view::PianoView;
use crate::shared::{actions::Command, types::Editor};

/// A menu entry that runs `command` on the editor.
pub(crate) fn item(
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
pub(crate) fn notes_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let strength = editor.clone();
    let timing = editor.clone();
    let velocity = editor.clone();
    menu.item(item(
        format!("{QUANTIZE_ITEM} ({}%)", view.quantize_strength),
        false,
        editor,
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
    .item(item(HUMANIZE_ITEM, false, editor, Command::Humanize))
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
    .item(item(CHOP_ITEM, false, editor, Command::Chop))
    .item(glyph_item(FlIcon::Glue, GLUE_ITEM, editor, Command::Glue))
    .item(item(STRUM_ITEM, false, editor, Command::Strum))
    .separator()
    .item(item(GROUP_ITEM, false, editor, Command::Group))
    .item(item(UNGROUP_ITEM, false, editor, Command::Ungroup))
}

/// Chord stamp shape for the Draw tool.
pub(crate) fn chord_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
) -> PopupMenu {
    let menu = menu.item(item(
        CHORD_NONE_ITEM,
        view.chord.is_none(),
        editor,
        Command::Chord(None),
    ));
    ChordKind::ALL.into_iter().fold(menu, |menu, kind| {
        menu.item(item(
            kind.label(),
            view.chord == Some(kind),
            editor,
            Command::Chord(Some(kind)),
        ))
    })
}

/// Scale type, root and snap toggle.
pub(crate) fn scale_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let menu = ScaleKind::ALL
        .into_iter()
        .fold(menu.label(SCALE_PREFIX), |menu, kind| {
            menu.item(item(
                kind.label(),
                view.scale.kind == kind,
                editor,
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
        editor,
        Command::ScaleSnap,
    ))
}

/// Toggles ghost notes, FL's ghost note icon.
pub(crate) fn ghost_toggle(view: PianoView, editor: WeakEntity<Editor>) -> ToolButton {
    ToolButton::new(GHOST_BUTTON_ID, FlIcon::GhostNotes, view.ghosts)
        .style(ToolStyle::Flat)
        .tip(GHOST_TOOLTIP.into())
        .shortcut(std::rc::Rc::new(super::actions::ToggleGhostNotes))
        .on_click(move |_, window, cx| {
            let _ = editor.update(cx, |editor, cx| editor.command(Command::Ghosts, window, cx));
        })
}

/// A text toggle for a glide draw mode (FL's Portamento and Slide buttons).
pub(crate) fn glide_toggle(
    view: PianoView,
    glide: Glide,
    editor: WeakEntity<Editor>,
) -> Option<Button> {
    let (id, label, tooltip) = match glide {
        Glide::Off => return None,
        Glide::Slide => (SLIDE_BUTTON_ID, SLIDE_LABEL, SLIDE_TOOLTIP),
        Glide::Portamento => (PORTA_BUTTON_ID, PORTA_LABEL, PORTA_TOOLTIP),
    };
    Some(
        Button::new(id)
            .xsmall()
            .label(label)
            .action_tip(
                tooltip,
                Some(if glide == Glide::Slide {
                    std::rc::Rc::new(super::actions::ToggleSlide)
                } else {
                    std::rc::Rc::new(super::actions::TogglePortamento)
                }),
            )
            .selected(view.glide == glide)
            .on_click(move |_, window, cx| {
                let _ = editor.update(cx, |editor, cx| {
                    editor.command(Command::Glide(glide), window, cx)
                });
            }),
    )
}

/// Event lane targets, with the current one checked.
pub(crate) fn lane_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
) -> PopupMenu {
    LaneTarget::ALL.into_iter().fold(menu, |menu, target| {
        menu.item(item(
            target.label(),
            view.lane == target,
            editor,
            Command::Lane(target),
        ))
    })
}

/// Color group for new notes.
pub(crate) fn color_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
) -> PopupMenu {
    (0..NOTE_COLOR_GROUPS).fold(menu, |menu, index| {
        let color = NoteColor::new(index);
        menu.item(item(
            format!("{COLOR_ITEM_PREFIX} {}", index + 1),
            view.color == color,
            editor,
            Command::NoteColor(color),
        ))
    })
}

/// A menu entry with an FL glyph before its label.
pub(crate) fn glyph_item(
    icon: FlIcon,
    label: &'static str,
    editor: &WeakEntity<Editor>,
    command: Command,
) -> PopupMenuItem {
    let editor = editor.clone();
    PopupMenuItem::element(move |_, cx| {
        let colors = theme(cx).colors;
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(FlGlyph::new(icon).color(colors.text))
            .child(label)
    })
    .on_click(move |_, window, cx| {
        let _ = editor.update(cx, |editor, cx| editor.command(command, window, cx));
    })
}
