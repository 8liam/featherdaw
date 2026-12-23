//! Pattern list and drag source.

use std::rc::Rc;

use gpui::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui::component::scroll::{Scrollbar, ScrollbarMode};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, UniformListScrollHandle, WeakEntity, Window, canvas, div, px, uniform_list,
};
use studio_core::{ChannelKind, PatternId, Tick};
use studio_state::actions::{DeletePattern, NextEmptyPattern, RenamePattern};
use studio_state::{AppState, WorkspaceState, types::DraggedPattern};
use studio_ui::ControlExt as _;

use studio_ui::{FlGlyph, FlIcon, Theme, ThemeColors, ToolButton, ToolStyle, theme};

use super::PlaceSource;
use super::config::*;
use super::paint::{miniature, overview_ink};
use super::preview::PatternPreview;
use crate::shared::config::{PATTERN_PICKER_GAP, PATTERN_PICKER_WIDTH};
use crate::shared::types::Editor;

struct PatternDrag {
    name: SharedString,
}

impl Render for PatternDrag {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .px_2()
            .py_1()
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.name.clone())
    }
}

/// Which clip type the picker lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ClipTab {
    #[default]
    Patterns,
    Audio,
    Automation,
}

impl ClipTab {
    const ALL: [Self; 3] = [Self::Patterns, Self::Audio, Self::Automation];

    fn glyph(self) -> FlIcon {
        match self {
            Self::Audio => FlIcon::Sample,
            Self::Automation => FlIcon::GraphEditor,
            Self::Patterns => FlIcon::PatternClip,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Audio => PICKER_TAB_AUDIO,
            Self::Automation => PICKER_TAB_AUTOMATION,
            Self::Patterns => PICKER_TAB_PATTERNS,
        }
    }
}

/// A picker item: its color bar, type icon and name, over the notes of a
/// pattern.
fn block(
    tab: ClipTab,
    name: SharedString,
    color: Hsla,
    chosen: bool,
    preview: Option<Rc<PatternPreview>>,
    cx: &App,
) -> gpui::Div {
    let colors = theme(cx).colors;
    let title = div()
        .w_full()
        .flex()
        .items_center()
        .pl(px(PICKER_ICON_INSET - PICKER_BAR_WIDTH))
        .gap(px(PICKER_ICON_GAP))
        .child(
            FlGlyph::new(tab.glyph())
                .size(px(CLIP_ICON_SIZE))
                .color(colors.text),
        )
        .child(div().flex_1().min_w_0().truncate().child(name));
    let title = match preview {
        Some(_) => title.h(px(PICKER_TITLE_HEIGHT)),
        None => title.h_full(),
    };
    div()
        .w(px(PICKER_ITEM_WIDTH))
        .h(px(PICKER_ITEM_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .text_size(px(PICKER_TEXT_SIZE))
        .text_color(colors.text)
        .rounded(px(CLIP_CORNER))
        .border_l(px(PICKER_BAR_WIDTH))
        .border_color(color)
        .bg(if chosen {
            colors.selected
        } else {
            colors.panel_header
        })
        .hover(|style| style.bg(colors.hover))
        .child(title)
        .children(preview.map(|preview| notes(preview, colors)))
}

/// The notes of a pattern along the bottom of its picker item.
fn notes(preview: Rc<PatternPreview>, colors: ThemeColors) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let ink = overview_ink(false, colors);
            let length = preview.length;
            miniature(&preview, Tick::ZERO, length, bounds, bounds, ink, window);
        },
    )
    .h(px(PICKER_NOTES_HEIGHT))
    .mx(px(PICKER_NOTES_INSET))
}

/// The scrollbar right of the list. It hides while every item fits.
fn scrollbar(bar: Scrollbar) -> impl IntoElement {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(PICKER_SCROLLBAR_LEFT))
        .w(px(PICKER_SCROLLBAR_WIDTH))
        .child(bar.mode(ScrollbarMode::Always))
}

/// Audio clip channels or automation envelopes of the project, with what a
/// click makes Draw and Paint place.
fn listed(tab: ClipTab, cx: &App) -> Vec<(SharedString, Hsla, PlaceSource)> {
    let project = AppState::global(cx).project.read(cx).project();
    match tab {
        ClipTab::Audio => project
            .channels
            .iter()
            .filter(|channel| matches!(channel.kind, ChannelKind::AudioClip { .. }))
            .map(|channel| {
                (
                    channel.name.clone().into(),
                    Theme::project_color(channel.color),
                    PlaceSource::Audio(channel.id),
                )
            })
            .collect(),
        ClipTab::Automation => project
            .automation
            .iter()
            .map(|automation| {
                (
                    automation.name.clone().into(),
                    Theme::project_color(automation.color),
                    PlaceSource::Automation(automation.id),
                )
            })
            .collect(),
        ClipTab::Patterns => Vec::new(),
    }
}

fn patterns(
    editor: WeakEntity<Editor>,
    place: PlaceSource,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = AppState::global(cx);
    let project = state.project.clone();
    let workspace = state.workspace.clone();
    let count = project.read(cx).project().patterns.len();
    let scroll = window
        .use_keyed_state(PICKER_SCROLL_STATE, cx, |_, _| {
            UniformListScrollHandle::new()
        })
        .read(cx)
        .clone();
    let list = uniform_list("patterns", count, move |range, _, cx| {
        let patterns = &project.read(cx).project().patterns;
        let current = workspace.read(cx).current_pattern;
        range
            .filter_map(|index| {
                let pattern = patterns.get(index)?;
                let id = pattern.id;
                let name: SharedString = pattern.name.clone().into();
                let drag_name = name.clone();
                let workspace = workspace.clone();
                let editor = editor.clone();
                let color = Theme::project_color(pattern.color);
                let preview = editor
                    .upgrade()
                    .and_then(|editor| editor.read(cx).pattern_preview(id, cx));
                let chosen = place == PlaceSource::Pattern && id == current;
                let item = block(ClipTab::Patterns, name.clone(), color, chosen, preview, cx)
                    .id(("pattern", id.0 as usize))
                    .control(Role::Button, cx)
                    .aria_label(name)
                    .cursor_pointer()
                    .on_click({
                        let workspace = workspace.clone();
                        move |event, window, cx| {
                            workspace
                                .update(cx, |workspace, cx| workspace.set_current_pattern(id, cx));
                            let _ = editor.update(cx, |editor, cx| {
                                editor.set_place(PlaceSource::Pattern, cx)
                            });
                            // FL: Shift+click renames.
                            if event.modifiers().shift {
                                window.dispatch_action(Box::new(RenamePattern), cx);
                            }
                        }
                    })
                    .on_drag(DraggedPattern { pattern: id }, move |_, _, _, cx| {
                        cx.new(|_| PatternDrag {
                            name: drag_name.clone(),
                        })
                    })
                    .context_menu(move |menu, window, cx| {
                        pattern_menu(menu, id, workspace.clone(), window, cx)
                    });
                Some(
                    div()
                        .h(px(PICKER_ITEM_HEIGHT + PICKER_ITEM_GAP))
                        .pl(px(PICKER_LIST_INSET))
                        .child(item),
                )
            })
            .collect::<Vec<_>>()
    })
    .size_full()
    .track_scroll(&scroll);
    div()
        .size_full()
        .child(list)
        .child(scrollbar(Scrollbar::vertical(&scroll)))
        .into_any_element()
}

/// FL's picker pattern menu: rename, transpose and delete. Each makes the
/// pattern current first, as the app's pattern commands act on that.
fn pattern_menu(
    menu: PopupMenu,
    pattern: PatternId,
    workspace: Entity<WorkspaceState>,
    window: &mut Window,
    cx: &mut gpui::Context<PopupMenu>,
) -> PopupMenu {
    let current = move |workspace: &Entity<WorkspaceState>, cx: &mut App| {
        workspace.update(cx, |workspace, cx| {
            workspace.set_current_pattern(pattern, cx)
        });
    };
    let rename = workspace.clone();
    let delete = workspace;
    menu.item(
        PopupMenuItem::new(PICKER_RENAME_ITEM).on_click(move |_, window, cx| {
            current(&rename, cx);
            window.dispatch_action(Box::new(RenamePattern), cx);
        }),
    )
    .submenu(PICKER_TRANSPOSE_SUBMENU, window, cx, move |menu, _, _| {
        PICKER_TRANSPOSE_STEPS
            .into_iter()
            .fold(menu, |menu, (label, semitones)| {
                menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    transpose(pattern, semitones, cx);
                }))
            })
    })
    .separator()
    .item(
        PopupMenuItem::new(PICKER_DELETE_ITEM).on_click(move |_, window, cx| {
            current(&delete, cx);
            window.dispatch_action(Box::new(DeletePattern), cx);
        }),
    )
}

/// Moves every note of `pattern` by `semitones` as one undo step.
pub(crate) fn transpose(pattern: PatternId, semitones: i8, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        match studio_core::transpose_pattern(store.project(), pattern, semitones) {
            Ok(edits) => {
                crate::shared::types::apply_batch(store, PICKER_TRANSPOSE_LABEL, edits, cx);
            }
            Err(error) => tracing::warn!(%error, "transpose failed"),
        }
    });
}

/// Audio clips or automation envelopes.
fn sources(
    tab: ClipTab,
    editor: WeakEntity<Editor>,
    place: PlaceSource,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let scroll = window
        .use_keyed_state(PICKER_SOURCES_SCROLL_STATE, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    let items = listed(tab, cx).into_iter().enumerate();
    let items = items.map(|(index, (name, color, source))| {
        let editor = editor.clone();
        block(tab, name.clone(), color, place == source, None, cx)
            .id((PICKER_ROW_ID, index))
            .control(Role::Button, cx)
            .aria_label(name)
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let _ = editor.update(cx, |editor, cx| editor.set_place(source, cx));
            })
    });
    div()
        .size_full()
        .child(
            div()
                .id(PICKER_LIST_ID)
                .size_full()
                .pl(px(PICKER_LIST_INSET))
                .flex()
                .flex_col()
                .gap(px(PICKER_ITEM_GAP))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children(items),
        )
        .child(scrollbar(Scrollbar::vertical(&scroll)))
        .into_any_element()
}

/// The row under the list with the button that adds a pattern, as the
/// toolbar's "+" does.
fn footer(tab: ClipTab) -> impl IntoElement {
    div()
        .h(px(PICKER_FOOTER_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .when(tab == ClipTab::Patterns, |this| {
            this.child(
                ToolButton::new(PICKER_ADD_ID, FlIcon::Add, false)
                    .style(ToolStyle::Flat)
                    .tip(PICKER_ADD_TIP.into())
                    .shortcut(Rc::new(NextEmptyPattern))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(NextEmptyPattern), cx);
                    }),
            )
        })
}

/// Clip picker with pattern, audio and automation tabs. A click picks what
/// Draw and Paint place, as FL Studio's picker panel does; patterns also drag
/// into the playlist.
pub(crate) fn picker(
    editor: WeakEntity<Editor>,
    place: PlaceSource,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = theme(cx).colors;
    let tab = window.use_keyed_state(PICKER_TAB_STATE, cx, |_, _| ClipTab::default());
    let current = *tab.read(cx);
    let tabs = ClipTab::ALL.into_iter().map(|choice| {
        let tab = tab.clone();
        ToolButton::new(choice.label(), choice.glyph(), current == choice)
            .style(ToolStyle::Flat)
            .tip(choice.label().into())
            .on_click(move |_, _, cx| {
                tab.update(cx, |tab, cx| {
                    *tab = choice;
                    cx.notify();
                })
            })
    });
    let list = match current {
        ClipTab::Patterns => patterns(editor, place, window, cx),
        other => sources(other, editor, place, window, cx),
    };
    div()
        .w(px(PATTERN_PICKER_WIDTH + PATTERN_PICKER_GAP))
        .pr(px(PATTERN_PICKER_GAP))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(colors.panel)
        .child(
            div()
                .h(px(PICKER_TABS_HEIGHT))
                .flex_shrink_0()
                .flex()
                .items_center()
                .pl(px(PICKER_TAB_INSET))
                .gap(px(PICKER_TAB_GAP))
                .children(tabs),
        )
        .child(div().relative().flex_1().min_h_0().child(list))
        .child(footer(current))
        .into_any_element()
}
