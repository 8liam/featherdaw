//! Browser view.

use gpui::component::button::Button;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::{
    AnyElement, App, AppContext as _, Context, ExternalPaths, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render,
    ScrollStrategy, SharedString, Styled as _, UniformListScrollHandle, Window, div, px,
    uniform_list,
};
use studio_library::{BrowserLists, EntryKind, load_lists};
use studio_state::{AppState, ChangeScope, ProjectEvent, ScanProgress};
use studio_ui::theme;

use super::actions;
use super::config::*;
use super::rows::build_rows;
use super::types::Browser;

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
                if this.last_preview.is_some()
                    && matches!(
                        event,
                        ProjectEvent::Loaded
                            | ProjectEvent::Changed(ChangeScope::Samples | ChangeScope::All)
                    )
                {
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
        Self {
            focus_handle: cx.focus_handle(),
            search,
            query: Default::default(),
            rows: build_rows(
                state.index(),
                &Default::default(),
                &Default::default(),
                &lists,
            ),
            lists,
            cursor: None,
            expanded: Default::default(),
            selected: None,
            last_preview: None,
            hovered: None,
            peaks: Default::default(),
            revision: state.index_revision(),
            scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        let library = AppState::global(cx).library.read(cx);
        if self.revision != library.index_revision() {
            self.revision = library.index_revision();
            self.expanded.clear();
            self.selected = None;
            self.cursor = None;
        }
        self.rows = build_rows(library.index(), &self.expanded, &self.query, &self.lists);
        cx.notify();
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
            let message = if self.query.text.trim().is_empty() {
                EMPTY
            } else {
                NO_MATCHES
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

impl Focusable for Browser {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Browser {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let header = div()
            .flex()
            .flex_col()
            .gap(px(PADDING))
            .p(px(PADDING))
            .bg(colors.panel_header)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(TITLE)
                    .child(div().debug_selector(|| "add-folder-button".into()).child(
                        Button::new("add-folder").label(ADD_FOLDER).on_click(
                            cx.listener(|this, _, window, cx| this.pick_folders(window, cx)),
                        ),
                    )),
            )
            .child(Input::new(&self.search));
        let header = match self.status(cx) {
            Some(status) => {
                header.child(div().text_xs().text_color(colors.text_muted).child(status))
            }
            None => header,
        };

        div()
            .id("sample-browser")
            .key_context(KEY_CONTEXT)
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
            .on_action(cx.listener(|this, _: &actions::NextMatch, _, cx| {
                if !this.query.text.trim().is_empty() {
                    this.move_selection(true, true, cx);
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                window.focus(&this.focus_handle, cx);
                Self::add_folders(paths.paths().to_vec(), cx);
                cx.stop_propagation();
            }))
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(colors.panel)
            .text_color(colors.text)
            .child(header)
            .child(self.tree(cx))
            .children(self.preview_strip(cx))
    }
}

#[cfg(all(test, debug_assertions))]
#[path = "tests.rs"]
mod tests;
