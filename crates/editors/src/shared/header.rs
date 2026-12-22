//! Editor toolbar in FL title bar order, shown in the editor or in the panel header.

use gpui::component::{
    Selectable as _, Sizable as _,
    button::ButtonVariants as _,
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, WeakEntity, Window, div,
    px,
};
use smallvec::smallvec;
use studio_core::Glide;
use studio_state::{AppState, EditTool};
use studio_ui::TooltipExt as _;
use studio_ui::focus_after_click;
use studio_ui::{FlGlyph, FlIcon, ToolButton, ToolStyle, theme};

use super::actions::Command;
use super::config::*;
use super::types::{Editor, Kind, Settings};
use crate::piano_roll::config::{
    COLOR_BUTTON_ID, COLOR_SWATCH_SIZE, COLOR_TOOLTIP, LANE_TARGET_BUTTON_ID, LANE_TARGET_MENU,
    LANE_TARGET_TOOLTIP,
};
use crate::piano_roll::menus::{
    chord_items, color_items, ghost_toggle, glide_toggle, item, lane_items, notes_items,
    scale_items,
};
use crate::piano_roll::paint::group_color;
use crate::piano_roll::view::PianoView;
use crate::playlist::config::{
    EDIT_PATTERNS_IN, PATTERN_EDIT_TARGETS, RULER_BUTTON_ID, RULER_TIME_LABEL, RULER_TOOLTIP,
    SCROLL_TO_POSITION_ITEM, SLIP,
};
use crate::playlist::ruler::RulerMode;

/// Edit tools in FL order. Slip shows in the playlist only; play selected is
/// left out until the engine plays a selection.
const TOOLS: [(EditTool, FlIcon, &str); 8] = [
    (EditTool::Draw, FlIcon::Pencil, DRAW),
    (EditTool::Paint, FlIcon::PaintBrush, PAINT),
    (EditTool::Delete, FlIcon::Delete, DELETE),
    (EditTool::Mute, FlIcon::Mute, MUTE),
    (EditTool::Slip, FlIcon::Slip, SLIP),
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
    studio_ui::button(id)
        .ghost()
        .compact()
        .xsmall()
        .size(px(GLYPH_BUTTON_SIZE))
        .bg(if active {
            colors.active
        } else {
            colors.panel.opacity(0.)
        })
        .tip(tooltip.into())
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

fn tool_action(kind: Kind, tool: EditTool) -> std::rc::Rc<dyn gpui::Action> {
    use crate::{piano_roll::actions as piano, playlist::actions as playlist};
    use std::rc::Rc;
    match (kind, tool) {
        (Kind::Playlist, EditTool::Draw) => Rc::new(playlist::SelectDrawTool),
        (Kind::Playlist, EditTool::Paint) => Rc::new(playlist::SelectPaintTool),
        (Kind::Playlist, EditTool::Mute) => Rc::new(playlist::SelectMuteTool),
        (Kind::Playlist, EditTool::Delete) => Rc::new(playlist::SelectDeleteTool),
        (Kind::Playlist, EditTool::Select) => Rc::new(playlist::SelectSelectTool),
        (Kind::Playlist, EditTool::Slice) => Rc::new(playlist::SelectSliceTool),
        (Kind::Playlist, EditTool::Zoom) => Rc::new(playlist::SelectZoomTool),
        (Kind::PianoRoll, EditTool::Draw) => Rc::new(piano::SelectDrawTool),
        (Kind::PianoRoll, EditTool::Paint) => Rc::new(piano::SelectPaintTool),
        (Kind::PianoRoll, EditTool::Mute) => Rc::new(piano::SelectMuteTool),
        (Kind::PianoRoll, EditTool::Delete) => Rc::new(piano::SelectDeleteTool),
        (Kind::PianoRoll, EditTool::Select) => Rc::new(piano::SelectSelectTool),
        (Kind::PianoRoll, EditTool::Slice) => Rc::new(piano::SelectSliceTool),
        (Kind::PianoRoll, EditTool::Zoom) => Rc::new(piano::SelectZoomTool),
        (_, EditTool::Slip) => Rc::new(playlist::SelectSlipTool),
    }
}

fn tool_buttons(state: &HeaderState) -> impl Iterator<Item = AnyElement> + '_ {
    TOOLS
        .into_iter()
        .filter(|(tool, _, _)| state.kind == Kind::Playlist || *tool != EditTool::Slip)
        .map(move |(tool, icon, label)| {
            let focus = state.focus.clone();
            ToolButton::new(label, icon, state.settings.tool == tool)
                .style(ToolStyle::Flat)
                .tip(label.into())
                .shortcut(tool_action(state.kind, tool))
                .on_click(move |event, window, cx| {
                    focus_after_click(event, &focus, window, cx);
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
/// The mouse wheel over it steps through the channels, as in FL.
fn channel_menu(editor: WeakEntity<Editor>, settings: Settings, cx: &App) -> AnyElement {
    let button = studio_ui::button(TITLE_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .h(px(GLYPH_BUTTON_SIZE))
        .label(piano_title(settings, cx))
        .tip(CHANNEL_TIP)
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
        });
    div()
        .id(CHANNEL_WHEEL_ID)
        .on_scroll(move |event, window, cx| {
            let lines = event.delta.pixel_delta(px(CHANNEL_WHEEL_LINE)).y;
            if lines == px(0.0) {
                return;
            }
            let delta = if lines > px(0.0) { -1 } else { 1 };
            let _ = editor.update(cx, |editor, cx| {
                editor.command(Command::Row(delta), window, cx)
            });
            cx.stop_propagation();
        })
        .child(button)
        .into_any_element()
}

/// FL's event editor target selector: the lane's property with a menu of the others.
fn lane_target_menu(view: PianoView, editor: WeakEntity<Editor>) -> AnyElement {
    studio_ui::button(LANE_TARGET_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .h(px(GLYPH_BUTTON_SIZE))
        .label(view.lane.label())
        .action_tip(
            LANE_TARGET_TOOLTIP,
            Some(std::rc::Rc::new(
                crate::piano_roll::actions::CycleEventTarget,
            )),
        )
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| lane_items(menu, view, &editor))
        .into_any_element()
}

/// FL's note color selector: a swatch of the group new notes get.
fn color_menu(view: PianoView, editor: WeakEntity<Editor>, cx: &App) -> AnyElement {
    let colors = theme(cx).colors;
    let probe = studio_core::Note {
        id: studio_core::NoteId(0),
        start: studio_core::Tick::ZERO,
        length: studio_core::Tick::ZERO,
        key: 0,
        velocity: 1.0,
        pan: 0.0,
        muted: false,
        expr: view.new_expression(),
    };
    studio_ui::button(COLOR_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .size(px(GLYPH_BUTTON_SIZE))
        .tip(COLOR_TOOLTIP)
        .child(
            div()
                .size(px(COLOR_SWATCH_SIZE))
                .rounded_sm()
                .bg(group_color(&probe, colors.note)),
        )
        .dropdown_menu(move |menu, _, _| color_items(menu, view, &editor))
        .into_any_element()
}

/// FL's ghost channel panel: every other channel, checked while its notes
/// show as ghosts.
fn ghost_channel_items(
    menu: PopupMenu,
    settings: Settings,
    editor: &WeakEntity<Editor>,
    cx: &App,
) -> PopupMenu {
    let state = AppState::global(cx);
    let hidden = &state.workspace.read(cx).ghost_notes.hidden;
    let channels: Vec<_> = state
        .project
        .read(cx)
        .project()
        .channels
        .iter()
        .filter(|channel| settings.channel != Some(channel.id))
        .map(|channel| {
            (
                channel.id,
                channel.name.clone(),
                !hidden.contains(&channel.id),
            )
        })
        .collect();
    channels.into_iter().fold(menu, |menu, (id, name, shown)| {
        menu.item(item(name, shown, editor, Command::GhostChannel(id)))
    })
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
                let lane = menu_editor.clone();
                let ghost_editor = menu_editor.clone();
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
                    settings.ghosts,
                    &menu_editor,
                    Command::Ghosts,
                ))
                .submenu(GHOST_CHANNELS_SUBMENU, window, cx, move |menu, _, cx| {
                    ghost_channel_items(menu, settings, &ghost_editor, cx)
                })
                .item(item(
                    VELOCITY_ITEM,
                    velocity,
                    &menu_editor,
                    Command::VelocityLane,
                ))
                .submenu(LANE_TARGET_MENU, window, cx, move |menu, _, _| {
                    lane_items(menu, view, &lane)
                })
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
            format!(
                "{SCALE_TIP}{TITLE_SEPARATOR}{}",
                crate::piano_roll::scale::label(view.scale)
            ),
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
    items.push(channel_menu(state.editor.clone(), settings, cx));
    items.push(lane_target_menu(view, state.editor.clone()));
    items.extend(
        [Glide::Portamento, Glide::Slide]
            .into_iter()
            .filter_map(|glide| glide_toggle(view, glide, state.editor.clone()))
            .map(|button| button.h(px(GLYPH_BUTTON_SIZE)).into_any_element()),
    );
    items.push(color_menu(view, state.editor.clone(), cx));
    // Pushes ghost to the right in the full-width editor row; collapses in the panel header.
    items.push(div().flex_1().into_any_element());
    items.push(ghost_toggle(settings.ghosts, state.editor.clone()).into_any_element());
    items
}

/// FL Studio's "Edit patterns in" choices, checked at the current one.
fn edit_patterns_in_items(menu: PopupMenu, cx: &App) -> PopupMenu {
    let workspace = AppState::global(cx).workspace.clone();
    let (current, scroll) = {
        let state = workspace.read(cx);
        (state.edit_patterns_in, state.scroll_to_position)
    };
    let toggle = workspace.clone();
    let menu = PATTERN_EDIT_TARGETS
        .into_iter()
        .fold(menu, |menu, (target, label)| {
            let workspace = workspace.clone();
            menu.item(
                PopupMenuItem::new(label)
                    .checked(target == current)
                    .on_click(move |_, _, cx| {
                        workspace.update(cx, |workspace, cx| {
                            workspace.set_edit_patterns_in(target, cx)
                        })
                    }),
            )
        });
    menu.separator().item(
        PopupMenuItem::new(SCROLL_TO_POSITION_ITEM)
            .checked(scroll)
            .on_click(move |_, _, cx| {
                toggle.update(cx, |workspace, cx| {
                    workspace.set_scroll_to_position(!scroll, cx)
                })
            }),
    )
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
                .submenu(EDIT_PATTERNS_IN, window, cx, |menu, _, cx| {
                    edit_patterns_in_items(menu, cx)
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
        studio_ui::button(RULER_BUTTON_ID)
            .xsmall()
            .h(px(GLYPH_BUTTON_SIZE))
            .label(RULER_TIME_LABEL)
            .tip(RULER_TOOLTIP)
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
            .size_full()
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
                EditTool::Slip,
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
