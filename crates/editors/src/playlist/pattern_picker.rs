//! Pattern list and drag source.

use gpui::Entity;
use gpui::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, WeakEntity, Window, div, px, uniform_list,
};
use studio_core::{ChannelKind, PatternId};
use studio_state::actions::{DeletePattern, RenamePattern};
use studio_state::{AppState, WorkspaceState, types::DraggedPattern};
use studio_ui::ControlExt as _;

use studio_ui::{FlIcon, Theme, ToolButton, ToolStyle, theme};

use super::PlaceSource;
use super::config::*;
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
    Audio,
    Automation,
    #[default]
    Patterns,
}

impl ClipTab {
    const ALL: [Self; 3] = [Self::Audio, Self::Automation, Self::Patterns];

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

/// A picker row: color bar and name.
fn row(name: SharedString, color: gpui::Hsla, cx: &App) -> gpui::Div {
    div()
        .w_full()
        .min_w_0()
        .h(theme(cx).sizes.browser_row_height)
        .flex_shrink_0()
        .flex()
        .items_center()
        .px(px(5.0))
        .text_size(px(12.0))
        .text_color(theme(cx).colors.text)
        .border_l(px(PICKER_BAR_WIDTH))
        .border_color(color)
        .child(div().flex_1().min_w_0().truncate().child(name))
}

/// Audio clip channels or automation envelopes of the project, with what a
/// click makes Draw and Paint place.
fn listed(tab: ClipTab, cx: &App) -> Vec<(SharedString, gpui::Hsla, PlaceSource)> {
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
    let colors = theme(cx).colors;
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
    uniform_list("patterns", count, move |range, _, cx| {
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
                Some(
                    row(name.clone(), color, cx)
                        .id(("pattern", id.0 as usize))
                        .control(Role::Button, cx)
                        .aria_label(name)
                        .cursor_pointer()
                        .when(place == PlaceSource::Pattern && id == current, |this| {
                            this.bg(colors.selected)
                        })
                        .hover(|style| style.bg(colors.hover))
                        .on_click({
                            let workspace = workspace.clone();
                            move |event, window, cx| {
                                workspace.update(cx, |workspace, cx| {
                                    workspace.set_current_pattern(id, cx)
                                });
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
                        }),
                )
            })
            .collect::<Vec<_>>()
    })
    .flex_1()
    .min_h_0()
    .w_full()
    .track_scroll(&scroll)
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

/// Clip picker with audio, automation and pattern tabs. A click picks what
/// Draw and Paint place, as FL Studio's picker panel does; patterns also drag
/// into the playlist.
pub(crate) fn picker(
    width: gpui::Pixels,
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
        other => div()
            .id(PICKER_LIST_ID)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(listed(other, cx).into_iter().enumerate().map(
                |(index, (name, color, source))| {
                    let editor = editor.clone();
                    row(name.clone(), color, cx)
                        .id((PICKER_ROW_ID, index))
                        .control(Role::Button, cx)
                        .aria_label(name)
                        .cursor_pointer()
                        .when(place == source, |this| this.bg(colors.selected))
                        .hover(|style| style.bg(colors.hover))
                        .on_click(move |_, _, cx| {
                            let _ = editor.update(cx, |editor, cx| editor.set_place(source, cx));
                        })
                },
            ))
            .into_any_element(),
    };
    div()
        .w(width)
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(colors.panel)
        .border_r_1()
        .border_color(colors.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(PICKER_TAB_GAP))
                .p(px(PICKER_TAB_PADDING))
                .children(tabs),
        )
        .child(list)
        .into_any_element()
}
