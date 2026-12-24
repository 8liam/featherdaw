//! Browser view.

use gpui::component::Sizable as _;
use gpui::component::button::ButtonVariants as _;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use studio_ui::TooltipExt as _;

use gpui::{
    AnyElement, App, AppContext as _, Context, ExternalPaths, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render, Role,
    ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use studio_library::{BrowserLists, EntryKind, load_lists};
use studio_state::{AppState, ChangeScope, ProjectEvent, ScanProgress};
use studio_ui::ControlExt as _;
use studio_ui::{FlGlyph, FlIcon, ToolButton, ToolStyle, theme};

use super::actions;
use super::config::*;
use super::history::Step;
use super::rows::{Sources, all_presets, build_rows};
use super::types::{Browser, BrowserTab};

/// Whether a dropped file is a project the app opens: `.osp` or FL Studio's
/// `.flp`.
fn is_project_file(path: &std::path::Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                studio_library::config::PROJECT_EXTENSIONS
                    .iter()
                    .any(|known| ext.eq_ignore_ascii_case(known))
            })
}

impl Browser {
    /// Creates the view.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH));
        let app = AppState::global(cx);
        let library = app.library.clone();
        let samples = app.samples.clone();
        let project = app.project.clone();
        let subscriptions = vec![
            cx.observe(&library, |this, _, cx| this.refresh_rows(cx)),
            cx.observe(&samples, |this, _, cx| {
                if this.last_preview.is_some() {
                    cx.notify();
                }
            }),
            cx.subscribe(&project, |this, _, event, cx| {
                if !matches!(
                    event,
                    ProjectEvent::Loaded
                        | ProjectEvent::Changed(ChangeScope::Samples | ChangeScope::All)
                ) {
                    return;
                }
                if this.tab == BrowserTab::Project {
                    this.refresh_rows(cx);
                } else if this.last_preview.is_some() {
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &search,
                window,
                |this, input, event, window, cx| match event {
                    InputEvent::Change => {
                        this.query.text = input.read(cx).value().to_string();
                        this.selected = None;
                        this.cursor = None;
                        this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        this.refresh_rows(cx);
                    }
                    InputEvent::PressEnter { .. } => window.focus(&this.focus_handle, cx),
                    _ => {}
                },
            ),
        ];
        let lists = load_lists().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not load the browser lists");
            BrowserLists::default()
        });
        let state = library.read(cx);
        let revision = state.index_revision();
        let mut browser = Self {
            focus_handle: cx.focus_handle(),
            search,
            query: Default::default(),
            rows: Vec::new(),
            lists,
            cursor: None,
            expanded: Default::default(),
            selected: None,
            last_preview: None,
            hovered: None,
            peaks: Default::default(),
            revision,
            scroll: UniformListScrollHandle::new(),
            tab: BrowserTab::default(),
            presets: None,
            plugins: Vec::new(),
            history: Default::default(),
            _subscriptions: subscriptions,
        };
        browser.refresh_rows(cx);
        browser
    }

    pub(super) fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let library = app.library.read(cx);
        let revision = library.index_revision();
        if self.revision != revision {
            self.revision = revision;
            self.expanded.clear();
            self.selected = None;
            self.cursor = None;
        }
        let index = library.index();
        if self.tab == BrowserTab::Presets
            && self
                .presets
                .as_ref()
                .is_none_or(|(seen, _)| *seen != revision)
        {
            self.presets = Some((revision, all_presets(index)));
        }
        let project: Vec<_> = if self.tab == BrowserTab::Project {
            let project = app.project.read(cx).project();
            project
                .samples
                .iter()
                .map(|sample| sample.path.clone())
                .collect()
        } else {
            Vec::new()
        };
        let sources = Sources {
            lists: &self.lists,
            project: &project,
            presets: self.presets.as_ref().map_or(&[], |(_, presets)| presets),
            plugins: &self.plugins,
        };
        self.rows = build_rows(self.tab, index, &self.expanded, &self.query, &sources);
        cx.notify();
    }

    pub(super) fn select_tab(&mut self, tab: BrowserTab, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.selected = None;
        self.cursor = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        if tab == BrowserTab::Plugins {
            let registry = AppState::global(cx)
                .engine
                .read(cx)
                .processors()
                .registry()
                .clone();
            let mut plugins: Vec<_> = registry
                .list()
                .map(|info| (SharedString::from(info.name.clone()), info.kind))
                .collect();
            plugins.sort_by_key(|(name, _)| name.to_lowercase());
            self.plugins = plugins;
        }
        self.refresh_rows(cx);
    }

    fn rescan(cx: &mut App) {
        let library = AppState::global(cx).library.clone();
        library.update(cx, |store, cx| store.rescan(cx));
    }

    fn add_folders(paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        let library = AppState::global(cx).library.clone();
        if let Err(error) = library.update(cx, |store, cx| store.add_folders(paths, cx)) {
            Self::hint(error, cx);
        }
    }

    fn pick_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some(PICK_FOLDERS.into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picked.await;
            let _ = this.update(cx, |_, cx| match result {
                Ok(Ok(Some(paths))) => Self::add_folders(paths, cx),
                Ok(Err(error)) => Self::hint(error, cx),
                _ => {}
            });
        })
        .detach();
    }

    pub(super) fn hint(message: impl std::fmt::Display, cx: &mut App) {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| state.set_hint(message.to_string(), cx));
    }

    fn move_selection(&mut self, forward: bool, wrap: bool, cx: &mut Context<Self>) {
        let index = AppState::global(cx).library.read(cx).index();
        let is_audio = |row: &&super::types::BrowserRow| {
            row.entry()
                .and_then(|row| index.entry(row.entry))
                .is_some_and(|entry| matches!(entry.kind, EntryKind::Audio(_)))
        };
        let position = self.cursor_row();
        let rows = self.rows.iter().enumerate();
        let next = if forward {
            rows.skip(position.map_or(0, |ix| ix + 1))
                .find(|(_, row)| is_audio(row))
                .or_else(|| {
                    wrap.then(|| self.rows.iter().enumerate().find(|(_, row)| is_audio(row)))
                        .flatten()
                })
        } else {
            rows.take(position.unwrap_or(self.rows.len()))
                .rev()
                .find(|(_, row)| is_audio(row))
        };
        if let Some((ix, row)) = next.and_then(|(ix, row)| Some((ix, row.entry()?))) {
            self.cursor = Some(ix);
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
            self.preview(row.entry, false, cx);
        }
    }

    /// Adds an instrument with the preset, or applies it to the selected channel.
    pub(super) fn open_preset(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        match crate::presets::open_in_project(path, cx) {
            Ok(_) => self.remember(path, cx),
            Err(error) => Self::hint(error, cx),
        }
    }

    fn status(&self, cx: &App) -> Option<SharedString> {
        let library = AppState::global(cx).library.read(cx);
        match library.scan_progress() {
            ScanProgress::Scanning {
                folders_done,
                folders_total,
                files_found,
            } => Some(
                format!("Scanning {folders_done}/{folders_total} folders · {files_found} samples")
                    .into(),
            ),
            ScanProgress::Idle => library.scan_error().cloned(),
        }
    }

    fn tree(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.rows.is_empty() {
            let message = if !self.query.text.trim().is_empty() {
                NO_MATCHES
            } else {
                match self.tab {
                    BrowserTab::All => EMPTY,
                    BrowserTab::Project => NO_PROJECT_FILES,
                    BrowserTab::Plugins => NO_PLUGINS,
                    BrowserTab::Presets => NO_PRESETS,
                    BrowserTab::Starred => NO_STARRED,
                }
            };
            return div()
                .flex_1()
                .p(px(PADDING))
                .text_sm()
                .text_color(theme(cx).colors.text_muted)
                .child(message)
                .into_any_element();
        }
        uniform_list(
            "browser-rows",
            self.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, window, cx| {
                range
                    .filter_map(|ix| this.render_row(ix, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0()
        .w_full()
        .into_any_element()
    }
}

impl Browser {
    /// Menu arrow, title, collapse and refresh, like FL's browser caption.
    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let browser = cx.entity();
        div()
            .debug_selector(|| "browser-title".into())
            .h(theme(cx).sizes.docked_title_height)
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(TITLE_GAP))
            .pl(px(TITLE_LEFT))
            .pr(px(TITLE_RIGHT))
            .bg(colors.panel_header)
            .text_xs()
            .child(
                studio_ui::button("browser-menu")
                    .xsmall()
                    .compact()
                    .w(px(MENU_WIDTH))
                    .min_w_0()
                    .px_0()
                    .mr(px(-TITLE_GAP))
                    .ghost()
                    .child(
                        FlGlyph::new(FlIcon::MenuTriangle)
                            .size(px(MENU_GLYPH))
                            .color(colors.text_muted),
                    )
                    .tip(MENU_HINT)
                    .dropdown_menu(move |menu, _, _| {
                        let add = browser.clone();
                        let collapse = browser.clone();
                        menu.item(
                            PopupMenuItem::new(ADD_FOLDER).on_click(move |_, window, cx| {
                                add.update(cx, |this, cx| this.pick_folders(window, cx));
                            }),
                        )
                        .item(PopupMenuItem::new(RESCAN).on_click(|_, _, cx| Self::rescan(cx)))
                        .item(PopupMenuItem::new(COLLAPSE_ALL).on_click(move |_, _, cx| {
                            collapse.update(cx, |this, cx| {
                                this.expanded.clear();
                                this.refresh_rows(cx);
                            });
                        }))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TITLE),
            )
            .child(
                ToolButton::new("browser-collapse", FlIcon::Collapse, false)
                    .style(ToolStyle::Flat)
                    .tip(COLLAPSE_HINT.into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.expanded.clear();
                        this.refresh_rows(cx);
                    })),
            )
            .child(
                ToolButton::new("browser-refresh", FlIcon::Refresh, false)
                    .style(ToolStyle::Flat)
                    .tip(REFRESH_HINT.into())
                    .on_click(|_, _, cx| Self::rescan(cx)),
            )
            .child(
                div().debug_selector(|| "add-folder-button".into()).child(
                    ToolButton::new("add-folder", FlIcon::FolderPlus, false)
                        .style(ToolStyle::Flat)
                        .tip(ADD_FOLDER.into())
                        .on_click(cx.listener(|this, _, window, cx| this.pick_folders(window, cx))),
                ),
            )
    }

    /// Tab glyphs of equal width. The label is the tooltip and spoken name.
    fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .debug_selector(|| "browser-tabs".into())
            .flex_none()
            .flex()
            .px(px(TAB_INSET))
            .py(px(TAB_MARGIN))
            .children(TABS.into_iter().map(|(tab, icon, label)| {
                let active = self.tab == tab;
                let ink = if active {
                    colors.tool_active_glyph
                } else {
                    colors.text_muted
                };
                let element = div()
                    .id(label)
                    .h(px(TAB_HEIGHT))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .control(Role::Tab, cx)
                    .aria_label(label)
                    .aria_selected(active)
                    .tip(label)
                    .child(FlGlyph::new(icon).size(px(TAB_GLYPH)).color(ink))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_tab(tab, cx)));
                if active {
                    element.bg(colors.active)
                } else {
                    element.hover(|s| s.bg(colors.hover))
                }
            }))
    }

    /// The search field along the bottom.
    fn search_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .debug_selector(|| "browser-search".into())
            .flex_none()
            .h(px(SEARCH_BAR_HEIGHT))
            .p(px(SEARCH_MARGIN))
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .rounded(px(SEARCH_CORNER))
                    .bg(colors.background)
                    .child(
                        Input::new(&self.search)
                            .xsmall()
                            .appearance(false)
                            .text_size(px(12.))
                            .prefix(
                                FlGlyph::new(FlIcon::Zoom)
                                    .size(px(ROW_GLYPH))
                                    .color(colors.text_muted),
                            ),
                    ),
            )
    }
}

impl Focusable for Browser {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Browser {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .id("sample-browser")
            .key_context(KEY_CONTEXT)
            .role(gpui::Role::Group)
            .aria_label(TITLE)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &actions::FocusSearch, window, cx| {
                this.search
                    .update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(cx.listener(|this, _: &actions::PreviousSample, _, cx| {
                this.move_selection(false, false, cx)
            }))
            .on_action(cx.listener(|this, _: &actions::NextSample, _, cx| {
                this.move_selection(true, false, cx)
            }))
            .on_action(
                cx.listener(|this, _: &actions::SelectPrevious, _, cx| this.move_cursor(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::SelectNext, _, cx| this.move_cursor(true, cx)),
            )
            .on_action(cx.listener(|this, _: &actions::CollapseFolder, _, cx| {
                this.set_folder_open(false, cx)
            }))
            .on_action(
                cx.listener(|this, _: &actions::ExpandFolder, _, cx| {
                    this.set_folder_open(true, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &actions::Activate, _, cx| this.activate(cx)))
            .on_action(cx.listener(|this, _: &actions::CollapseAll, _, cx| {
                this.expanded.clear();
                this.refresh_rows(cx);
            }))
            .on_action(
                cx.listener(|this, _: &actions::Back, _, cx| this.step_history(Step::Back, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::Forward, _, cx| {
                    this.step_history(Step::Forward, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &actions::NextMatch, _, cx| {
                if !this.query.text.trim().is_empty() {
                    this.move_selection(true, true, cx);
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                window.focus(&this.focus_handle, cx);
                let (projects, rest): (Vec<_>, Vec<_>) = paths
                    .paths()
                    .iter()
                    .cloned()
                    .partition(|path| is_project_file(path));
                let (midi, folders): (Vec<_>, Vec<_>) = rest
                    .into_iter()
                    .partition(|path| studio_project::midi::is_midi_file(path));
                // One project replaces another, so only the first opens.
                if let Some(path) = projects.into_iter().next() {
                    studio_state::actions::request_open(path, cx);
                }
                for path in midi {
                    studio_state::actions::request_import_midi(path, cx);
                }
                if !folders.is_empty() {
                    Self::add_folders(folders, cx);
                }
                cx.stop_propagation();
            }))
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(colors.panel)
            .text_color(colors.text)
            .child(self.title_bar(cx))
            .child(self.tabs(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .pt(px(TREE_TOP))
                    .child(self.tree(cx)),
            )
            .children(self.preview_strip(cx))
            .children(self.status(cx).map(|status| {
                div()
                    .p(px(PADDING))
                    .bg(colors.panel_header)
                    .text_xs()
                    .text_color(colors.text_muted)
                    .child(status)
            }))
            .child(self.search_bar(cx))
    }
}

#[cfg(all(test, debug_assertions))]
#[path = "tests.rs"]
mod tests;
