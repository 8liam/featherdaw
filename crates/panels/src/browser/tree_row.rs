//! Browser tree rows and drag sources.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::component::tooltip::Tooltip;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_library::EntryKind;
use studio_state::{AppState, DraggedSample};
use studio_ui::{FlGlyph, theme};

use super::config::*;
use super::types::{Browser, BrowserRow, Section};

impl Browser {
    pub(super) fn render_row(
        &mut self,
        ix: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let row = match *self.rows.get(ix)? {
            BrowserRow::Header(section) => return Some(self.render_header(section, cx)),
            BrowserRow::Plugin(plugin) => return self.render_plugin(ix, plugin, cx),
            BrowserRow::Entry(row) => row,
        };
        let library = AppState::global(cx).library.read(cx);
        let entry = library.index().entry(row.entry)?;
        let id = entry.id;
        let folder = entry.kind == EntryKind::Folder;
        let preset = entry.kind == EntryKind::Preset;
        let project = entry.kind == EntryKind::Project;
        let file = entry.kind.is_file();
        let path = entry.path.clone();
        let favorite = file && self.is_favorite(&path);
        let star_path = path.clone();
        let root = library.index().root_folder(id);
        let name = SharedString::from(if preset {
            entry.path.file_stem().map_or_else(
                || entry.name.clone(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        } else {
            entry.name.clone()
        });
        let sample = matches!(entry.kind, EntryKind::Audio(_)).then(|| DraggedSample {
            path: entry.path.clone(),
            name: name.clone(),
        });
        let palette = *theme(cx);
        let colors = palette.colors;
        let icon = if preset {
            PRESET_GLYPH
        } else if project {
            PROJECT_GLYPH
        } else if folder {
            FOLDER_GLYPH
        } else {
            AUDIO_GLYPH
        };
        // Folders the user added show in green, as in FL.
        let ink = if root.is_some() {
            colors.led_on
        } else {
            colors.text
        };
        let mut element = div()
            .id(("browser-row", ix))
            .debug_selector({
                let name = name.clone();
                move || format!("browser-row-{name}")
            })
            .flex()
            .items_center()
            .h(palette.sizes.browser_row_height)
            .w_full()
            .min_w_0()
            .pl(px(PADDING + INDENT * f32::from(row.depth)))
            .pr(px(PADDING))
            .gap(px(PADDING))
            .text_sm()
            .cursor_pointer()
            .text_color(ink)
            .hover(|style| style.bg(colors.panel_header))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover(id, *hovered, cx);
            }))
            .when(folder, |element| {
                element.child(
                    div()
                        .flex_none()
                        .child(if row.expanded { OPEN } else { CLOSED }),
                )
            })
            .child(
                div()
                    .flex_none()
                    .child(FlGlyph::new(icon).size(px(ROW_GLYPH)).color(ink)),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.cursor = Some(ix);
                    if project {
                        this.selected = Some(id);
                        if event.click_count() == 2 {
                            studio_state::actions::request_open(path.clone(), cx);
                        } else {
                            Self::hint(PROJECT_HINT, cx);
                        }
                        cx.notify();
                    } else if folder {
                        if !this.expanded.remove(&id) {
                            this.expanded.insert(id);
                        }
                        this.refresh_rows(cx);
                    } else if preset {
                        // A double click sends two events. The first one did the work.
                        this.selected = Some(id);
                        if event.click_count() <= 1 {
                            this.open_preset(&path, cx);
                        }
                        cx.notify();
                    } else {
                        this.preview(id, event.modifiers().alt, cx);
                    }
                }),
            );
        if file {
            element = element.child(
                div()
                    .id("favorite")
                    .flex_none()
                    .w(px(STAR_WIDTH))
                    .when(!favorite, |star| star.opacity(STAR_OFF_OPACITY))
                    .child(
                        FlGlyph::new(STAR_GLYPH)
                            .size(px(ROW_GLYPH))
                            .color(if favorite {
                                colors.accent
                            } else {
                                colors.text_muted
                            }),
                    )
                    .tooltip(move |window, cx| {
                        let label = if favorite {
                            REMOVE_FAVORITE
                        } else {
                            ADD_FAVORITE
                        };
                        Tooltip::new(label).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_favorite(&star_path, cx);
                    })),
            );
        }
        if self.selected == Some(id) {
            element = element.bg(colors.selection);
        }
        if let Some(sample) = sample {
            let browser = cx.weak_entity();
            element = element.on_drag(sample, move |sample, _, _, cx| {
                let path = sample.path.clone();
                let _ = browser.update(cx, |browser, cx| browser.remember(&path, cx));
                cx.new(|_| DragPreview(sample.name.clone()))
            });
        }
        if let Some(root) = root
            && library.folders().iter().any(|folder| folder.id == root)
        {
            return Some(
                element
                    .context_menu(move |menu, _, _| {
                        menu.item(PopupMenuItem::new(REMOVE).on_click(move |_, _, cx| {
                            let library = AppState::global(cx).library.clone();
                            library.update(cx, |store, cx| store.remove_folder(root, cx));
                        }))
                        .item(PopupMenuItem::new(RESCAN).on_click(|_, _, cx| {
                            let library = AppState::global(cx).library.clone();
                            library.update(cx, |store, cx| store.rescan(cx));
                        }))
                    })
                    .into_any_element(),
            );
        }
        Some(element.into_any_element())
    }
}

impl Browser {
    fn render_header(&self, section: Section, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme(cx);
        let label = match section {
            Section::Favorites => FAVORITES,
            Section::Recent => RECENT,
            Section::Instruments => INSTRUMENTS,
            Section::Effects => EFFECTS,
        };
        div()
            .flex()
            .items_end()
            .h(palette.sizes.browser_row_height)
            .px(px(PADDING))
            .text_xs()
            .text_color(palette.colors.text_muted)
            .child(label)
            .into_any_element()
    }
}

impl Browser {
    /// A plugin name. Plugins are added from the channel rack or a mixer slot.
    fn render_plugin(
        &self,
        ix: usize,
        plugin: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (name, _) = self.plugins.get(plugin)?;
        let palette = *theme(cx);
        let colors = palette.colors;
        Some(
            div()
                .id(("browser-plugin", ix))
                .flex()
                .items_center()
                .h(palette.sizes.browser_row_height)
                .w_full()
                .min_w_0()
                .pl(px(PADDING + INDENT))
                .pr(px(PADDING))
                .gap(px(PADDING))
                .text_sm()
                .hover(|style| style.bg(colors.panel_header))
                .child(
                    div().flex_none().child(
                        FlGlyph::new(PLUGIN_GLYPH)
                            .size(px(ROW_GLYPH))
                            .color(colors.text),
                    ),
                )
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .on_click(|_, _, cx| Self::hint(PLUGIN_HINT, cx))
                .into_any_element(),
        )
    }
}

struct DragPreview(SharedString);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .text_sm()
            .px(px(PADDING))
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.0.clone())
    }
}
