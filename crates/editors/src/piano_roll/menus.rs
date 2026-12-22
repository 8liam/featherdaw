//! Piano roll menu contents, shared by the menu arrow and the glyph menus.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::Button,
    menu::{PopupMenu, PopupMenuItem},
};
use gpui::{Context, ParentElement as _, SharedString, Styled as _, WeakEntity, Window, div};
use studio_core::{FlipAxis, Glide, NOTE_ARP_OCTAVES_MAX, NOTE_COLOR_GROUPS, NoteColor, Parity};
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, ToolButton, ToolStyle, theme};

use super::chord::ChordKind;
use super::config::*;
use super::lane_target::LaneTarget;
use super::scale::{ScaleKind, kind_label};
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

/// A submenu of `(value, label)` choices with the current one checked.
fn choice_menu<T: Copy + PartialEq>(
    menu: PopupMenu,
    choices: impl IntoIterator<Item = (T, String)>,
    current: T,
    editor: &WeakEntity<Editor>,
    command: fn(T) -> Command,
) -> PopupMenu {
    choices.into_iter().fold(menu, |menu, (value, label)| {
        menu.item(item(label, value == current, editor, command(value)))
    })
}

fn signed_choices() -> impl Iterator<Item = (i8, String)> {
    SIGNED_PRESETS
        .into_iter()
        .map(|value| (value, format!("{value:+}%")))
}

/// Note tools: quantize, humanize, chop, glue, strum, arpeggiate, legato,
/// flip, scale snap, limit and select. They act on the selection, or on
/// every note when nothing is selected.
pub(crate) fn notes_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let menu = quantize_items(menu, view, editor, window, cx).separator();
    let menu = humanize_items(menu, view, editor, window, cx)
        .separator()
        .item(item(CHOP_ITEM, false, editor, Command::Chop))
        .item(item(CHOP_PATTERN_ITEM, false, editor, Command::ChopPattern))
        .item(glyph_item(FlIcon::Glue, GLUE_ITEM, editor, Command::Glue))
        .item(item(LEGATO_ITEM, false, editor, Command::Legato))
        .separator();
    let menu = strum_items(menu, view, editor, window, cx).separator();
    let menu = arp_items(menu, view, editor, window, cx)
        .separator()
        .item(item(
            FLIP_TIME_ITEM,
            false,
            editor,
            Command::Flip(FlipAxis::Time),
        ))
        .item(item(
            FLIP_PITCH_ITEM,
            false,
            editor,
            Command::Flip(FlipAxis::Pitch),
        ))
        .item(item(
            SCALE_SNAP_ITEM,
            false,
            editor,
            Command::SnapNotesToScale,
        ))
        .separator();
    let menu = limit_items(menu, view, editor, window, cx)
        .separator()
        .item(item(GROUP_ITEM, false, editor, Command::Group))
        .item(item(UNGROUP_ITEM, false, editor, Command::Ungroup))
        .separator();
    let select = editor.clone();
    menu.submenu(SELECT_MENU, window, cx, move |menu, _, _| {
        menu.item(item(
            SELECT_KEYS_ITEM,
            false,
            &select,
            Command::SelectSameKeys,
        ))
        .item(item(
            SELECT_VELOCITY_ITEM,
            false,
            &select,
            Command::SelectSameVelocity,
        ))
        .item(item(
            SELECT_ODD_ITEM,
            false,
            &select,
            Command::SelectParity(Parity::Odd),
        ))
        .item(item(
            SELECT_EVEN_ITEM,
            false,
            &select,
            Command::SelectParity(Parity::Even),
        ))
    })
}

fn quantize_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let strength = editor.clone();
    let parts = editor.clone();
    let swing = editor.clone();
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
    .submenu(QUANTIZE_PARTS_MENU, window, cx, move |menu, _, _| {
        choice_menu(
            menu,
            QUANTIZE_PARTS.map(|(value, label)| (value, label.to_owned())),
            view.quantize_parts,
            &parts,
            Command::QuantizeParts,
        )
    })
    .submenu(SWING_MENU, window, cx, move |menu, _, _| {
        percent_menu(
            menu,
            SWING_PRESETS,
            view.quantize_swing,
            &swing,
            Command::QuantizeSwing,
        )
    })
}

fn humanize_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let timing = editor.clone();
    let velocity = editor.clone();
    let pan = editor.clone();
    let fine = editor.clone();
    menu.item(item(HUMANIZE_ITEM, false, editor, Command::Humanize))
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
        .submenu(HUMANIZE_PAN_MENU, window, cx, move |menu, _, _| {
            percent_menu(
                menu,
                HUMANIZE_PRESETS,
                view.humanize_pan,
                &pan,
                Command::HumanizePan,
            )
        })
        .submenu(HUMANIZE_FINE_MENU, window, cx, move |menu, _, _| {
            percent_menu(
                menu,
                HUMANIZE_PRESETS,
                view.humanize_fine,
                &fine,
                Command::HumanizeFine,
            )
        })
}

fn strum_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let time = editor.clone();
    let tension = editor.clone();
    let velocity = editor.clone();
    menu.item(item(STRUM_ITEM, false, editor, Command::Strum))
        .submenu(STRUM_TIME_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                STRUM_TIME_PRESETS.map(|ticks| (ticks, format!("{ticks} {STRUM_TIME_UNIT}"))),
                view.strum_time,
                &time,
                Command::StrumTime,
            )
        })
        .submenu(STRUM_TENSION_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                signed_choices(),
                view.strum_tension,
                &tension,
                Command::StrumTension,
            )
        })
        .submenu(STRUM_VELOCITY_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                signed_choices(),
                view.strum_velocity,
                &velocity,
                Command::StrumVelocity,
            )
        })
        .item(item(
            STRUM_DOWN_ITEM,
            view.strum_down,
            editor,
            Command::StrumDown,
        ))
}

fn arp_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let direction = editor.clone();
    let octaves = editor.clone();
    menu.item(item(ARP_ITEM, false, editor, Command::Arpeggiate))
        .submenu(ARP_DIRECTION_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                ARP_DIRECTIONS.map(|(value, label)| (value, label.to_owned())),
                view.arp_direction,
                &direction,
                Command::ArpDirection,
            )
        })
        .submenu(ARP_OCTAVES_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                (1..=NOTE_ARP_OCTAVES_MAX).map(|count| (count, count.to_string())),
                view.arp_octaves,
                &octaves,
                Command::ArpOctaves,
            )
        })
}

fn limit_items(
    menu: PopupMenu,
    view: PianoView,
    editor: &WeakEntity<Editor>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let keys = editor.clone();
    let velocity = editor.clone();
    menu.item(item(LIMIT_ITEM, false, editor, Command::Limit))
        .submenu(LIMIT_KEYS_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                LIMIT_OCTAVE_PRESETS.map(|octave| {
                    let high = octave + LIMIT_OCTAVES - 1;
                    (octave, format!("C{octave} to B{high}"))
                }),
                view.limit_octave,
                &keys,
                Command::LimitOctave,
            )
        })
        .submenu(LIMIT_VELOCITY_MENU, window, cx, move |menu, _, _| {
            choice_menu(
                menu,
                LIMIT_VELOCITY_PRESETS
                    .map(|(quiet, loud)| ((quiet, loud), format!("{quiet}% to {loud}%"))),
                view.limit_velocity,
                &velocity,
                |(quiet, loud)| Command::LimitVelocity(quiet, loud),
            )
        })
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
                kind_label(kind),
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
pub(crate) fn ghost_toggle(on: bool, editor: WeakEntity<Editor>) -> ToolButton {
    ToolButton::new(GHOST_BUTTON_ID, FlIcon::GhostNotes, on)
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
        studio_ui::button(id)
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
