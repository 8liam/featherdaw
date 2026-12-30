//! The preset browser under the wrapper bar: search, category chips,
//! favourites, and renaming, deleting and saving user presets.

use std::path::{Path, PathBuf};

use gpui::component::button::ButtonVariants as _;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::{Selectable as _, Sizable as _};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, prelude::FluentBuilder as _, px,
};
use studio_project::{
    PresetEntry, PresetSource, delete_user_preset, list_presets, preset_key, rename_user_preset,
    set_favourite,
};
use studio_state::AppState;
use studio_ui::{ControlExt as _, FlGlyph, FlIcon, ThemeColors, TooltipExt as _};

use super::config::*;
use super::preset_filter::{PresetFilter, search_words, shows, tag_chips, typed_tags};
use super::presets::hint;
use super::types::ParamEditor;
use crate::presets::{self, LoadedPreset};

/// The open browser of one editor.
pub(crate) struct PresetBrowser {
    search: Entity<InputState>,
    query: String,
    pub(super) filter: PresetFilter,
    /// Presets of the processor, read when the browser opens and after each
    /// change to the files.
    pub(super) entries: Vec<PresetEntry>,
    rename: Option<(PathBuf, Entity<InputState>, Subscription)>,
    confirm_delete: Option<PathBuf>,
    pub(super) save: Option<SaveForm>,
    _search: Subscription,
}

/// The name and tags fields of a save.
pub(super) struct SaveForm {
    pub(super) name: Entity<InputState>,
    pub(super) tags: Entity<InputState>,
    _subscriptions: [Subscription; 2],
}

fn processor(editor: &ParamEditor, cx: &gpui::App) -> Option<studio_plugin::ProcessorId> {
    AppState::global(cx)
        .project
        .read(cx)
        .project()
        .processor(editor.key)
        .map(|config| config.processor.clone())
}

impl ParamEditor {
    /// Opens or closes the preset browser.
    pub(super) fn toggle_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser.take().is_none() {
            self.open_browser(window, cx);
        }
        cx.notify();
    }

    fn open_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(PRESET_SEARCH));
        let subscription = cx.subscribe_in(&search, window, |this, input, event, _, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(browser) = this.browser.as_mut()
            {
                browser.query = input.read(cx).value().to_string();
                cx.notify();
            }
        });
        self.browser = Some(PresetBrowser {
            search,
            query: String::new(),
            filter: PresetFilter::default(),
            entries: Vec::new(),
            rename: None,
            confirm_delete: None,
            save: None,
            _search: subscription,
        });
        self.refresh_presets(cx);
    }

    /// Reads the preset list again, after a file changed.
    pub(super) fn refresh_presets(&mut self, cx: &mut Context<Self>) {
        let entries = processor(self, cx)
            .map(|processor| list_presets(&processor))
            .unwrap_or_default();
        if let Some(browser) = self.browser.as_mut() {
            browser.entries = entries;
        }
        cx.notify();
    }

    /// Opens the save form in the browser, named after the current preset.
    pub(super) fn open_save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser.is_none() {
            self.open_browser(window, cx);
        }
        let name = self
            .current
            .as_ref()
            .map(|loaded| loaded.name.clone())
            .unwrap_or_default();
        let name_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder(SAVE_NAME);
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let tags_input = cx.new(|cx| InputState::new(window, cx).placeholder(SAVE_TAGS));
        let on_enter = |this: &mut Self,
                        _: &Entity<InputState>,
                        event: &InputEvent,
                        _: &mut Window,
                        cx: &mut Context<Self>| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.commit_save(cx);
            }
        };
        let subscriptions = [
            cx.subscribe_in(&name_input, window, on_enter),
            cx.subscribe_in(&tags_input, window, on_enter),
        ];
        if let Some(browser) = self.browser.as_mut() {
            browser.save = Some(SaveForm {
                name: name_input,
                tags: tags_input,
                _subscriptions: subscriptions,
            });
        }
        cx.notify();
    }

    pub(super) fn commit_save(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self
            .browser
            .as_ref()
            .and_then(|browser| browser.save.as_ref())
        else {
            return;
        };
        let name = form.name.read(cx).value().to_string();
        let tags = typed_tags(&form.tags.read(cx).value());
        match presets::save_user(self.key, &name, &tags, cx) {
            Ok((path, preset)) => {
                hint(format!("{SAVED_PREFIX} {}", preset.name), cx);
                self.current = Some(LoadedPreset {
                    name: preset.name,
                    path,
                    config: preset.config,
                });
                if let Some(browser) = self.browser.as_mut() {
                    browser.save = None;
                }
                self.refresh_presets(cx);
            }
            Err(error) => hint(error, cx),
        }
    }

    fn start_preset_rename(
        &mut self,
        path: PathBuf,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, _, cx| {
            if !matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                return;
            }
            let Some((path, _, _)) = this
                .browser
                .as_mut()
                .and_then(|browser| browser.rename.take())
            else {
                return;
            };
            let name = input.read(cx).value().to_string();
            this.rename_preset(&path, &name, cx);
        });
        if let Some(browser) = self.browser.as_mut() {
            browser.rename = Some((path, input, subscription));
        }
        cx.notify();
    }

    pub(super) fn rename_preset(&mut self, path: &Path, name: &str, cx: &mut Context<Self>) {
        let unchanged = self
            .browser
            .as_ref()
            .and_then(|browser| browser.entries.iter().find(|entry| entry.path == path))
            .is_some_and(|entry| entry.name == name.trim());
        if unchanged {
            cx.notify();
            return;
        }
        match rename_user_preset(path, name) {
            Ok(new) => {
                if let Some(loaded) = self.current.as_mut().filter(|loaded| loaded.path == path) {
                    loaded.path = new;
                    name.trim().clone_into(&mut loaded.name);
                }
            }
            Err(error) => hint(error.to_string(), cx),
        }
        self.refresh_presets(cx);
    }

    /// Deletes a user preset on the second click.
    pub(super) fn delete_preset(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };
        if browser.confirm_delete.as_ref() != Some(&path) {
            browser.confirm_delete = Some(path);
            cx.notify();
            return;
        }
        browser.confirm_delete = None;
        let name = browser
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.name.clone())
            .unwrap_or_default();
        match delete_user_preset(&path) {
            Ok(()) => {
                hint(format!("{DELETED_PREFIX} {name}"), cx);
                if self
                    .current
                    .as_ref()
                    .is_some_and(|loaded| loaded.path == path)
                {
                    self.current = None;
                }
            }
            Err(error) => hint(error.to_string(), cx),
        }
        self.refresh_presets(cx);
    }

    pub(super) fn toggle_favourite(
        &mut self,
        path: &Path,
        favourite: bool,
        cx: &mut Context<Self>,
    ) {
        let result = preset_key(path)
            .ok_or_else(|| presets::NO_FOLDER.to_owned())
            .and_then(|key| set_favourite(&key, favourite).map_err(|error| error.to_string()));
        if let Err(error) = result {
            hint(error, cx);
        }
        self.refresh_presets(cx);
    }

    pub(super) fn pick_filter(&mut self, filter: PresetFilter, cx: &mut Context<Self>) {
        if let Some(browser) = self.browser.as_mut() {
            browser.filter = filter;
        }
        cx.notify();
    }

    /// The browser panel, or nothing while it is closed.
    pub(super) fn browser_panel(
        &self,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let browser = self.browser.as_ref()?;
        let words = search_words(&browser.query);
        let current = self.current.as_ref().map(|loaded| loaded.path.as_path());
        let rows: Vec<AnyElement> = browser
            .entries
            .iter()
            .filter(|entry| shows(entry, &words, &browser.filter))
            .enumerate()
            .map(|(index, entry)| {
                self.preset_row(
                    browser,
                    index,
                    entry,
                    current == Some(entry.path.as_path()),
                    colors,
                    cx,
                )
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(NO_MATCHES)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(CONTROL_GAP))
                .p(px(SECTION_PADDING))
                .rounded(px(SECTION_CORNER))
                .border_1()
                .border_color(colors.border)
                .bg(colors.panel)
                .child(
                    div().debug_selector(|| PRESET_SEARCH_ID.into()).child(
                        Input::new(&browser.search)
                            .xsmall()
                            .prefix(FlGlyph::new(FlIcon::Zoom).size(px(GLYPH_SIZE))),
                    ),
                )
                .child(self.chips(browser, cx))
                .children(browser.save.as_ref().map(|form| save_row(form, cx)))
                .child(
                    div()
                        .id(PRESET_LIST_ID)
                        .flex()
                        .flex_col()
                        .max_h(px(PRESET_LIST_HEIGHT))
                        .overflow_y_scroll()
                        .children(rows)
                        .children(empty),
                )
                .into_any_element(),
        )
    }

    fn chips(&self, browser: &PresetBrowser, cx: &mut Context<Self>) -> AnyElement {
        let fixed = [
            (CHIP_ALL.to_owned(), PresetFilter::All),
            (CHIP_FAVOURITES.to_owned(), PresetFilter::Favourites),
            (CHIP_FACTORY.to_owned(), PresetFilter::Factory),
            (CHIP_USER.to_owned(), PresetFilter::User),
        ];
        let tags = tag_chips(&browser.entries, MAX_TAG_CHIPS)
            .into_iter()
            .map(|tag| (tag.clone(), PresetFilter::Tag(tag)));
        let chips = fixed
            .into_iter()
            .chain(tags)
            .enumerate()
            .map(|(index, (label, filter))| {
                let selected = browser.filter == filter;
                studio_ui::button((PRESET_CHIP_ID, index))
                    .xsmall()
                    .ghost()
                    .selected(selected)
                    .label(label)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.pick_filter(filter.clone(), cx)),
                    )
            });
        div()
            .flex()
            .flex_wrap()
            .gap(px(CONTROL_GAP))
            .children(chips)
            .into_any_element()
    }

    fn preset_row(
        &self,
        browser: &PresetBrowser,
        index: usize,
        entry: &PresetEntry,
        current: bool,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let user = entry.source == PresetSource::User;
        let (path, favourite) = (entry.path.clone(), entry.favourite);
        let star = {
            let path = path.clone();
            div()
                .id((PRESET_STAR_ID, index))
                .flex_shrink_0()
                .cursor_pointer()
                .tip(STAR_TOOLTIP)
                .control(Role::Button, cx)
                .aria_toggled(favourite.into())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_favourite(&path, !favourite, cx);
                }))
                .child(
                    FlGlyph::new(FlIcon::Star)
                        .size(px(GLYPH_SIZE))
                        .color(if favourite {
                            colors.accent
                        } else {
                            colors.text_muted
                        }),
                )
        };
        let renaming = browser
            .rename
            .as_ref()
            .filter(|(renamed, _, _)| *renamed == entry.path)
            .map(|(_, input, _)| input.clone());
        let name: AnyElement = match renaming {
            Some(input) => div()
                .flex_1()
                .child(Input::new(&input).xsmall())
                .into_any_element(),
            None => {
                let path = path.clone();
                div()
                    .id((PRESET_ROW_ID, index))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .cursor_pointer()
                    .control(Role::Button, cx)
                    .aria_label(entry.name.clone())
                    .aria_selected(current)
                    .text_sm()
                    .text_color(if current { colors.accent } else { colors.text })
                    .on_click(cx.listener(move |this, _, _, cx| this.load_file(&path, cx)))
                    .child(entry.name.clone())
                    .into_any_element()
            }
        };
        let tags = div()
            .flex_shrink_0()
            .max_w(px(PRESET_TAGS_WIDTH))
            .truncate()
            .text_xs()
            .text_color(colors.text_muted)
            .child(entry.tags.join(", "));
        let edits = user.then(|| {
            let confirming = browser.confirm_delete.as_ref() == Some(&entry.path);
            let (rename_path, delete_path) = (path.clone(), path.clone());
            let name = entry.name.clone();
            let delete: AnyElement = if confirming {
                studio_ui::button((CONFIRM_DELETE_ID, index))
                    .xsmall()
                    .danger()
                    .label(CONFIRM_DELETE)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.delete_preset(delete_path.clone(), cx);
                    }))
                    .into_any_element()
            } else {
                row_glyph(
                    (PRESET_DELETE_ID, index),
                    FlIcon::Delete,
                    DELETE_TOOLTIP,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.delete_preset(delete_path.clone(), cx);
                }))
                .into_any_element()
            };
            div()
                .flex()
                .items_center()
                .gap(px(CONTROL_GAP))
                .child(
                    row_glyph(
                        (PRESET_RENAME_ID, index),
                        FlIcon::Pencil,
                        RENAME_TOOLTIP,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_preset_rename(rename_path.clone(), name.clone(), window, cx);
                    })),
                )
                .child(delete)
        });
        div()
            .flex()
            .items_center()
            .gap(px(CONTROL_GAP))
            .h(px(PRESET_ROW_HEIGHT))
            .px(px(CONTROL_GAP))
            .rounded(px(GLYPH_CORNER))
            .when(current, |row| row.bg(colors.selected))
            .hover(move |style| style.bg(colors.hover))
            .child(star)
            .child(name)
            .child(tags)
            .children(edits)
            .into_any_element()
    }
}

fn save_row(form: &SaveForm, cx: &mut Context<ParamEditor>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(CONTROL_GAP))
        .child(div().flex_1().child(Input::new(&form.name).xsmall()))
        .child(div().flex_1().child(Input::new(&form.tags).xsmall()))
        .child(
            studio_ui::button(SAVE_BUTTON_ID)
                .xsmall()
                .primary()
                .label(SAVE_BUTTON)
                .on_click(cx.listener(|this, _, _, cx| this.commit_save(cx))),
        )
        .child(
            studio_ui::button(SAVE_CANCEL_ID)
                .xsmall()
                .ghost()
                .label(SAVE_CANCEL)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(browser) = this.browser.as_mut() {
                        browser.save = None;
                    }
                    cx.notify();
                })),
        )
        .into_any_element()
}

fn row_glyph(
    id: (&'static str, usize),
    icon: FlIcon,
    tooltip: &'static str,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let colors = studio_ui::theme(cx).colors;
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(GLYPH_BUTTON))
        .rounded(px(GLYPH_CORNER))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(colors.hover))
        .tip(tooltip)
        .control(Role::Button, cx)
        .child(
            FlGlyph::new(icon)
                .size(px(GLYPH_SIZE))
                .color(colors.text_muted),
        )
}
