//! Browser tree rows and drag sources.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use studio_ui::{ControlExt as _, TooltipExt as _};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_library::EntryKind;
use studio_state::{AppState, DraggedSample};
use studio_ui::{FlGlyph, FlIcon, theme};

use super::config::*;
use super::types::{Browser, BrowserRow, Section};

/// The context menu item that loads an entry, if it can be loaded.
fn load_label(kind: EntryKind) -> Option<&'static str> {
    match kind {
        EntryKind::Folder => None,
        EntryKind::Audio(_) => Some(SEND_TO_CHANNEL),
        EntryKind::Preset => Some(OPEN_PRESET),
        EntryKind::Project => Some(OPEN_PROJECT),
    }
}

/// The glyph of an entry row. Expanded folders show an open folder.
pub(super) fn entry_glyph(kind: EntryKind, expanded: bool) -> FlIcon {
    match kind {
        EntryKind::Folder if expanded => OPEN_FOLDER_GLYPH,
        EntryKind::Folder => FOLDER_GLYPH,
        EntryKind::Audio(_) => AUDIO_GLYPH,
        EntryKind::Preset => PRESET_GLYPH,
        EntryKind::Project => PROJECT_GLYPH,
    }
}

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
        let kind = entry.kind;
        let folder = entry.kind == EntryKind::Folder;
        let preset = entry.kind == EntryKind::Preset;
        let project = entry.kind == EntryKind::Project;
        let file = entry.kind.is_file();
        let path = entry.path.clone();
        let favorite = file && self.is_favorite(&path);
        let menu_path = path.clone();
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
        let colors = theme(cx).colors;
        let icon = entry_glyph(entry.kind, row.expanded);
        let selected = self.selected == Some(id);
        let ink = if selected || row.expanded {
            colors.tool_active_glyph
        } else {
            colors.text_muted
        };
        // The arrow keys move through the rows, so a row is not a tab stop.
        let mut element = div()
            .id(("browser-row", ix))
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_selected(selected)
            .when(folder, |element| element.aria_expanded(row.expanded))
            .debug_selector({
                let name = name.clone();
                move || format!("browser-row-{name}")
            })
            .flex()
            .items_center()
            .h(theme(cx).sizes.browser_row_height)
            .w_full()
            .min_w_0()
            .pl(px(PADDING + INDENT * f32::from(row.depth)))
            .pr(px(3.))
            .gap(px(ROW_GAP))
            .text_size(px(12.))
            .cursor_pointer()
            .text_color(colors.text)
            .when(folder || selected, |row| {
                row.font_weight(FontWeight::SEMIBOLD)
            })
            .hover(move |style| {
                style.bg(if selected {
                    colors.active
                } else {
                    colors.hover
                })
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover(id, *hovered, cx);
            }))
            .child(div().flex_none().w(px(CARET)).when(folder, |caret| {
                caret.child(
                    FlGlyph::new(if row.expanded { OPEN } else { CLOSED })
                        .size(px(CARET))
                        .color(ink),
                )
            }))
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
                    this.visit(id, cx);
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
        // Middle-click loads a sample or preset on the selected channel, as in FL.
        if sample.is_some() || preset {
            element = element.on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.cursor = Some(ix);
                    this.selected = Some(id);
                    this.visit(id, cx);
                    this.load_entry(id, cx);
                    cx.notify();
                }),
            );
        }
        if file {
            element = element.child(Self::favorite_button(
                menu_path.clone(),
                favorite,
                self.cursor_row() == Some(ix),
                cx,
            ));
        }
        if selected {
            element = element.bg(colors.selected);
        }
        if let Some(sample) = sample {
            let browser = cx.weak_entity();
            element = element.on_drag(sample, move |sample, _, _, cx| {
                let path = sample.path.clone();
                let _ = browser.update(cx, |browser, cx| browser.remember(&path, cx));
                cx.new(|_| DragPreview(sample.name.clone()))
            });
        }
        let root = root.filter(|root| library.folders().iter().any(|folder| folder.id == *root));
        let browser = cx.weak_entity();
        let element = element.context_menu(move |menu, _, _| {
            let mut menu = menu;
            if let Some(label) = load_label(kind) {
                let browser = browser.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let _ = browser.update(cx, |this, cx| this.load_entry(id, cx));
                }));
            }
            if kind.is_file() {
                let browser = browser.clone();
                let path = menu_path.clone();
                let label = if favorite {
                    REMOVE_FAVORITE
                } else {
                    ADD_FAVORITE
                };
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let _ = browser.update(cx, |this, cx| this.toggle_favorite(&path, cx));
                }));
            }
            if let Some(root) = root {
                menu = menu
                    .item(PopupMenuItem::new(REMOVE).on_click(move |_, _, cx| {
                        let library = AppState::global(cx).library.clone();
                        library.update(cx, |store, cx| store.remove_folder(root, cx));
                    }))
                    .item(PopupMenuItem::new(RESCAN).on_click(|_, _, cx| {
                        let library = AppState::global(cx).library.clone();
                        library.update(cx, |store, cx| store.rescan(cx));
                    }));
            }
            let path = menu_path.clone();
            menu.item(PopupMenuItem::new(REVEAL).on_click(move |_, _, cx| cx.reveal_path(&path)))
        });
        Some(element.into_any_element())
    }
}

impl Browser {
    pub(super) fn favorite_button(
        star_path: std::path::PathBuf,
        favorite: bool,
        tab_stop: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .id("favorite")
            .flex_none()
            .w(px(STAR_WIDTH))
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .when(!favorite, |star| star.opacity(STAR_OFF_OPACITY))
            .child(
                FlGlyph::new(STAR_GLYPH)
                    .size(px(ROW_GLYPH))
                    .color(if favorite {
                        colors.tool_active_glyph
                    } else {
                        colors.text_muted
                    }),
            )
            .tip(if favorite {
                REMOVE_FAVORITE
            } else {
                ADD_FAVORITE
            })
            .when(tab_stop, |star| star.control(Role::Button, cx))
            .aria_toggled(favorite.into())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_favorite(&star_path, cx);
            }))
    }

    fn render_header(&self, section: Section, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let label = match section {
            Section::Favorites => FAVORITES,
            Section::Recent => RECENT,
            Section::Instruments => INSTRUMENTS,
            Section::Effects => EFFECTS,
        };
        div()
            .flex()
            .items_center()
            .h(theme(cx).sizes.browser_row_height)
            .px(px(PADDING))
            .text_xs()
            .text_color(colors.text_muted)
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
        let colors = theme(cx).colors;
        Some(
            div()
                .id(("browser-plugin", ix))
                .flex()
                .items_center()
                .h(theme(cx).sizes.browser_row_height)
                .w_full()
                .min_w_0()
                .pl(px(PADDING + CARET + ROW_GAP))
                .pr(px(3.))
                .gap(px(ROW_GAP))
                .text_size(px(12.))
                .hover(|style| style.bg(colors.hover))
                .child(
                    div().flex_none().child(
                        FlGlyph::new(PLUGIN_GLYPH)
                            .size(px(ROW_GLYPH))
                            .color(colors.text_muted),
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
            .text_size(px(12.))
            .px(px(PADDING))
            .bg(colors.panel_header)
            .text_color(colors.text)
            .child(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use studio_library::AudioFormat;

    use super::*;

    #[test]
    fn rows_use_the_glyph_of_their_kind() {
        assert_eq!(entry_glyph(EntryKind::Folder, false), FlIcon::Folder);
        assert_eq!(entry_glyph(EntryKind::Folder, true), FlIcon::FolderOpen);
        let audio = EntryKind::Audio(AudioFormat::Wav);
        assert_eq!(entry_glyph(audio, false), FlIcon::Sample);
        assert_eq!(entry_glyph(EntryKind::Preset, false), FlIcon::Preset);
        assert_eq!(entry_glyph(EntryKind::Project, false), FlIcon::ProjectFile);
    }

    #[test]
    fn only_files_offer_a_load_item() {
        assert_eq!(load_label(EntryKind::Folder), None);
        let audio = EntryKind::Audio(AudioFormat::Wav);
        assert_eq!(load_label(audio), Some(SEND_TO_CHANNEL));
        assert_eq!(load_label(EntryKind::Preset), Some(OPEN_PRESET));
        assert_eq!(load_label(EntryKind::Project), Some(OPEN_PROJECT));
    }
}
