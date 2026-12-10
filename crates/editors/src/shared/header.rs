//! Editor toolbar in FL title bar order, shown in the editor or in the panel header.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use smallvec::smallvec;
use studio_state::{AppState, EditTool};
use studio_ui::{FlGlyph, FlIcon, ToolButton, ToolStyle, theme};

use super::actions::Command;
use super::config::*;
use super::types::{Editor, Kind, Settings};
use crate::piano_roll::menus::{chord_items, ghost_toggle, item, notes_items, scale_items};
use crate::piano_roll::view::PianoView;
use crate::playlist::config::{RULER_BUTTON_ID, RULER_TIME_LABEL, RULER_TOOLTIP};
use crate::playlist::ruler::RulerMode;

/// Edit tools both editors show, in FL order. Slip and play selected are left
/// out until the state crate has a slip tool and the engine plays a selection.
const TOOLS: [(EditTool, FlIcon, &str); 7] = [
    (EditTool::Draw, FlIcon::Pencil, DRAW),
    (EditTool::Paint, FlIcon::PaintBrush, PAINT),
    (EditTool::Delete, FlIcon::Delete, DELETE),
    (EditTool::Mute, FlIcon::Mute, MUTE),
    (EditTool::Slice, FlIcon::Slice, SLICE),
    (EditTool::Select, FlIcon::Select, SELECT),
    (EditTool::Zoom, FlIcon::Zoom, ZOOM),
];

/// What the toolbar shows, copied out of the editor so building it borrows nothing.
#[derive(Clone)]
pub(crate) struct HeaderState {
    kind: Kind,
    settings: Settings,
    piano: PianoView,
    ruler: RulerMode,
    velocity: bool,
    focus: FocusHandle,
    editor: WeakEntity<Editor>,
}

impl Editor {
    pub(in crate::shared) fn header_state(&self, editor: WeakEntity<Editor>) -> HeaderState {
        HeaderState {
            kind: self.kind,
            settings: self.settings,
            piano: self.piano,
            ruler: self.ruler,
            velocity: self.velocity,
            focus: self.focus.clone(),
            editor,
        }
    }
}

/// A flat glyph button that opens a menu.
fn glyph_menu(
    id: &'static str,
    icon: FlIcon,
    active: bool,
    tooltip: impl Into<SharedString>,
    cx: &App,
    build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> AnyElement {
    let colors = theme(cx).colors;
    let color = if active {
        colors.tool_active_glyph
    } else {
        colors.text_muted
    };
    Button::new(id)
        .ghost()
        .compact()
        .xsmall()
        .size(px(GLYPH_BUTTON_SIZE))
        .tooltip(tooltip.into())
        .child(FlGlyph::new(icon).size(px(GLYPH_SIZE)).color(color))
        .dropdown_menu(build)
        .into_any_element()
}

fn snap_items(menu: PopupMenu, settings: Settings) -> PopupMenu {
    SNAP_CHOICES.into_iter().fold(menu, |menu, (snap, label)| {
        menu.item(
            PopupMenuItem::new(label)
                .checked(settings.snap == snap)
                .on_click(move |_, _, cx| {
                    let workspace = AppState::global(cx).workspace.clone();
                    workspace.update(cx, |workspace, cx| workspace.set_snap(snap, cx));
                }),
        )
    })
}

fn tool_buttons(state: &HeaderState) -> impl Iterator<Item = AnyElement> + '_ {
    TOOLS.into_iter().map(move |(tool, icon, label)| {
        let focus = state.focus.clone();
        ToolButton::new(label, icon, state.settings.tool == tool)
            .style(ToolStyle::Flat)
            .tooltip(label.into())
            .on_click(move |_, window, cx| {
                focus.focus(window, cx);
                Editor::set_tool(tool, cx);
            })
            .into_any_element()
    })
}

fn gap() -> AnyElement {
    div().w(px(GROUP_GAP)).flex_shrink_0().into_any_element()
}

fn piano_title(settings: Settings, cx: &App) -> SharedString {
    let project = AppState::global(cx).project.read(cx).project();
    settings
        .channel
        .and_then(|id| project.channel(id))
        .map_or_else(
            || PIANO_TITLE.into(),
            |channel| format!("{PIANO_TITLE}{TITLE_SEPARATOR}{}", channel.name).into(),
        )
}

/// "Piano roll - <channel>" with a caret menu that picks the target channel.
fn channel_menu(settings: Settings, cx: &App) -> AnyElement {
    Button::new(TITLE_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .h(px(GLYPH_BUTTON_SIZE))
        .label(piano_title(settings, cx))
        .tooltip(CHANNEL_TIP)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            let channels: Vec<_> = project
                .channels
                .iter()
                .map(|channel| (channel.id, channel.name.clone()))
                .collect();
            channels.into_iter().fold(menu, |menu, (id, name)| {
                menu.item(
                    PopupMenuItem::new(name)
                        .checked(settings.channel == Some(id))
                        .on_click(move |_, _, cx| {
                            let workspace = AppState::global(cx).workspace.clone();
                            workspace.update(cx, |workspace, cx| {
                                workspace.set_selected_channels(smallvec![id], cx)
                            });
                        }),
                )
            })
        })
        .into_any_element()
}

fn piano_items(state: &HeaderState, cx: &App) -> Vec<AnyElement> {
    let view = state.piano;
    let settings = state.settings;
    let menu_editor = state.editor.clone();
    let wrench_editor = state.editor.clone();
    let scale_editor = state.editor.clone();
    let chord_editor = state.editor.clone();
    let velocity = state.velocity;
    let mut items = vec![
        glyph_menu(
            MENU_BUTTON_ID,
            FlIcon::MenuTriangle,
            false,
            PIANO_MENU_TIP,
            cx,
            move |menu, window, cx| {
                let notes = menu_editor.clone();
                let scale = menu_editor.clone();
                let chord = menu_editor.clone();
                menu.submenu(NOTES_SUBMENU, window, cx, move |menu, window, cx| {
                    notes_items(menu, view, &notes, window, cx)
                })
                .submenu(SCALE_SUBMENU, window, cx, move |menu, window, cx| {
                    scale_items(menu, view, &scale, window, cx)
                })
                .submenu(CHORD_SUBMENU, window, cx, move |menu, _, _| {
                    chord_items(menu, view, &chord)
                })
                .submenu(SNAP_SUBMENU, window, cx, move |menu, _, _| {
                    snap_items(menu, settings)
                })
                .separator()
                .item(item(
                    GHOSTS_ITEM,
                    view.ghosts,
                    &menu_editor,
                    Command::Ghosts,
                ))
                .item(item(
                    VELOCITY_ITEM,
                    velocity,
                    &menu_editor,
                    Command::VelocityLane,
                ))
            },
        ),
        glyph_menu(
            WRENCH_BUTTON_ID,
            FlIcon::Wrench,
            false,
            WRENCH_TIP,
            cx,
            move |menu, window, cx| notes_items(menu, view, &wrench_editor, window, cx),
        ),
        glyph_menu(
            SNAP_BUTTON_ID,
            FlIcon::Magnet,
            settings.snap != studio_core::Snap::None,
            SNAP_TIP,
            cx,
            move |menu, _, _| snap_items(menu, settings),
        ),
        glyph_menu(
            SCALE_BUTTON_ID,
            FlIcon::ScaleNote,
            view.snap_to_scale,
            format!("{SCALE_TIP}{TITLE_SEPARATOR}{}", view.scale.label()),
            cx,
            move |menu, window, cx| scale_items(menu, view, &scale_editor, window, cx),
        ),
        glyph_menu(
            CHORD_BUTTON_ID,
            FlIcon::ChordStamp,
            view.chord.is_some(),
            CHORD_TIP,
            cx,
            move |menu, _, _| chord_items(menu, view, &chord_editor),
        ),
        gap(),
    ];
    items.extend(tool_buttons(state));
    items.push(gap());
    items.push(channel_menu(settings, cx));
    // Pushes ghost to the right in the full-width editor row; collapses in the panel header.
    items.push(div().flex_1().into_any_element());
    items.push(
        ghost_toggle(view, state.editor.clone())
            .h(px(GLYPH_BUTTON_SIZE))
            .into_any_element(),
    );
    items
}

fn playlist_items(state: &HeaderState, cx: &App) -> Vec<AnyElement> {
    let settings = state.settings;
    let menu_editor = state.editor.clone();
    let time = state.ruler == RulerMode::Time;
    let mut items = vec![
        glyph_menu(
            MENU_BUTTON_ID,
            FlIcon::MenuTriangle,
            false,
            PLAYLIST_MENU_TIP,
            cx,
            move |menu, window, cx| {
                menu.submenu(SNAP_SUBMENU, window, cx, move |menu, _, _| {
                    snap_items(menu, settings)
                })
                .separator()
                .item(item(
                    TIME_RULER_ITEM,
                    time,
                    &menu_editor,
                    Command::RulerMode,
                ))
                .item(item(SHOW_ALL_ITEM, false, &menu_editor, Command::ShowAll))
            },
        ),
        glyph_menu(
            SNAP_BUTTON_ID,
            FlIcon::Magnet,
            settings.snap != studio_core::Snap::None,
            SNAP_TIP,
            cx,
            move |menu, _, _| snap_items(menu, settings),
        ),
        gap(),
    ];
    items.extend(tool_buttons(state));
    items.push(gap());
    items.push(
        div()
            .flex_shrink_0()
            .whitespace_nowrap()
            .child(PLAYLIST_TITLE)
            .into_any_element(),
    );
    let editor = state.editor.clone();
    items.push(
        Button::new(RULER_BUTTON_ID)
            .xsmall()
            .h(px(GLYPH_BUTTON_SIZE))
            .label(RULER_TIME_LABEL)
            .tooltip(RULER_TOOLTIP)
            .selected(time)
            .on_click(move |_, window, cx| {
                let _ = editor.update(cx, |editor, cx| {
                    editor.command(Command::RulerMode, window, cx)
                });
            })
            .into_any_element(),
    );
    items
}

/// Toolbar controls left to right.
pub(in crate::shared) fn header_items(state: &HeaderState, cx: &App) -> Vec<AnyElement> {
    match state.kind {
        Kind::PianoRoll => piano_items(state, cx),
        Kind::Playlist => playlist_items(state, cx),
    }
}

/// The toolbar as its own view, for `FloatingPanel::set_header_controls`.
pub(crate) struct EditorHeader {
    editor: Entity<Editor>,
    _subscriptions: [Subscription; 2],
}

impl EditorHeader {
    pub(crate) fn new(editor: Entity<Editor>, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            _subscriptions: [
                cx.observe(&editor, |_, _, cx| cx.notify()),
                // Channel renames change the title without touching the piano roll model.
                cx.observe(&project, |_, _, cx| cx.notify()),
            ],
            editor,
        }
    }
}

impl Render for EditorHeader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.editor.read(cx).header_state(self.editor.downgrade());
        div()
            .h_full()
            .flex()
            .items_center()
            .gap(px(TOOL_GAP))
            .text_size(px(HEADER_TEXT_SIZE))
            .children(header_items(&state, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_follow_fl_title_bar_order() {
        let order: Vec<EditTool> = TOOLS.iter().map(|(tool, _, _)| *tool).collect();
        assert_eq!(
            order,
            [
                EditTool::Draw,
                EditTool::Paint,
                EditTool::Delete,
                EditTool::Mute,
                EditTool::Slice,
                EditTool::Select,
                EditTool::Zoom,
            ]
        );
    }

    #[test]
    fn magnet_menu_offers_every_snap_once() {
        for (snap, _) in SNAP_CHOICES {
            let count = SNAP_CHOICES
                .iter()
                .filter(|(other, _)| *other == snap)
                .count();
            assert_eq!(count, 1, "{snap:?}");
        }
    }
}
