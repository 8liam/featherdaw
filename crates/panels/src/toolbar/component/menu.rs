//! Fills a toolbar dropdown from the main menu spec, as the native menu bar
//! does: same items, check marks and recent projects.

use std::path::{Path, PathBuf};

use gpui::component::menu::PopupMenu;
use gpui::{Context, Window};
use studio_state::menu::{CLEAR_RECENT, MenuCommand, MenuEntry, ToggleState};

fn recent_files() -> Vec<PathBuf> {
    studio_project::load_settings()
        .map(|settings| settings.recent_files)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read the recent projects");
            Vec::new()
        })
}

fn fill_recent(mut menu: PopupMenu) -> PopupMenu {
    let recent = recent_files();
    for (index, path) in recent
        .iter()
        .take(studio_project::config::RECENT_FILES_LIMIT)
        .enumerate()
    {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        menu = menu.menu_with_disabled(
            name.into_owned(),
            MenuCommand::OpenRecent(index).action(),
            !Path::exists(path),
        );
    }
    menu.separator().menu_with_disabled(
        CLEAR_RECENT,
        MenuCommand::ClearRecent.action(),
        recent.is_empty(),
    )
}

pub(super) fn fill(
    mut menu: PopupMenu,
    entries: &'static [MenuEntry],
    toggles: ToggleState,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    for entry in entries {
        menu = match entry {
            MenuEntry::Item(item) => match item.toggle {
                Some(toggle) => {
                    menu.menu_with_check(item.label, toggles.is_on(toggle), item.command.action())
                }
                None => menu.menu(item.label, item.command.action()),
            },
            MenuEntry::Separator => menu.separator(),
            MenuEntry::Submenu(spec) => {
                let entries = spec.entries;
                menu.submenu(spec.label, window, cx, move |menu, window, cx| {
                    fill(menu, entries, toggles, window, cx)
                })
            }
            MenuEntry::RecentProjects(label) => {
                menu.submenu(*label, window, cx, |menu, _, _| fill_recent(menu))
            }
        };
    }
    menu
}
