//! Browser tree rows and drag sources.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_library::EntryKind;
use studio_state::{AppState, DraggedSample};
use studio_ui::theme;

use super::config::*;
use super::types::Browser;

impl Browser {
    pub(super) fn render_row(
        &mut self,
        ix: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let row = *self.rows.get(ix)?;
        let library = AppState::global(cx).library.read(cx);
        let entry = library.index().entry(row.entry)?;
        let id = entry.id;
        let folder = entry.kind == EntryKind::Folder;
        let preset = entry.kind == EntryKind::Preset;
        let path = entry.path.clone();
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
            PRESET
        } else if !folder {
            AUDIO
        } else if row.expanded {
            OPEN
        } else {
            CLOSED
        };
        let mut element = div()
            .id(("browser-row", id.0 as usize))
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
            .text_color(if root.is_some() {
                colors.accent
            } else {
                colors.text
            })
            .hover(|style| style.bg(colors.panel_header))
            .child(div().flex_none().child(icon))
            .child(div().min_w_0().truncate().child(name))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    if folder {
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
        if self.selected == Some(id) {
            element = element.bg(colors.selection);
        }
        if let Some(sample) = sample {
            element = element.on_drag(sample, |sample, _, _, cx| {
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
