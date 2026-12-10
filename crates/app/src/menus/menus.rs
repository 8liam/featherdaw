//! The native menu bar, built from the shared main menu spec.

use std::path::{Path, PathBuf};

use gpui::{Action, App, Global, Menu, MenuItem, SharedString};
use studio_state::menu::{CLEAR_RECENT, MAIN_MENU, MenuEntry, MenuItemSpec, MenuSpec, ToggleState};
use studio_ui::bindings::shortcut_label;

use super::config::*;
use super::types::*;
use crate::keymap::Quit;
use crate::utils::recent_entries;

impl FromMenu {
    /// The action the menu item stands for.
    pub(crate) fn action(&self) -> Box<dyn Action> {
        self.0.action()
    }
}

/// What the installed menu bar shows, so it is rebuilt only on change.
#[derive(Debug, Default, PartialEq)]
struct Installed {
    recent: Vec<PathBuf>,
    toggles: ToggleState,
}

impl Global for Installed {}

fn menu(name: impl Into<SharedString>, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.into(),
        items,
        disabled: false,
    }
}

fn label(spec: &MenuItemSpec) -> SharedString {
    match spec.key {
        Some(key) => format!("{}{KEY_OPEN}{}{KEY_CLOSE}", spec.label, shortcut_label(key)).into(),
        None => spec.label.into(),
    }
}

fn item(spec: &MenuItemSpec, toggles: ToggleState) -> MenuItem {
    let item = if spec.key.is_some() {
        MenuItem::action(label(spec), FromMenu(spec.command))
    } else {
        MenuItem::Action {
            name: label(spec),
            action: spec.command.action(),
            os_action: None,
            checked: false,
            disabled: false,
        }
    };
    item.checked(spec.toggle.is_some_and(|toggle| toggles.is_on(toggle)))
}

fn recent_menu(name: &'static str, recent: &[PathBuf]) -> Menu {
    let mut items: Vec<MenuItem> = recent_entries(recent, Path::exists)
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            MenuItem::action(entry.name, FromMenu(MenuCommand::OpenRecent(index)))
                .disabled(!entry.available)
        })
        .collect();
    let empty = items.is_empty();
    items.extend([
        MenuItem::separator(),
        MenuItem::action(CLEAR_RECENT, ClearRecent).disabled(empty),
    ]);
    menu(name, items)
}

fn build(spec: &MenuSpec, recent: &[PathBuf], toggles: ToggleState) -> Menu {
    let items = spec
        .entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item(spec) => item(spec, toggles),
            MenuEntry::Separator => MenuItem::separator(),
            MenuEntry::Submenu(spec) => MenuItem::submenu(build(spec, recent, toggles)),
            MenuEntry::RecentProjects(name) => MenuItem::submenu(recent_menu(name, recent)),
        })
        .collect();
    menu(spec.label, items)
}

fn bar_with(recent: &[PathBuf], toggles: ToggleState) -> Vec<Menu> {
    let app = menu(
        APP_MENU,
        vec![
            MenuItem::action(HIDE, Hide),
            MenuItem::separator(),
            MenuItem::action(QUIT, Quit),
        ],
    );
    std::iter::once(app)
        .chain(MAIN_MENU.iter().map(|spec| build(spec, recent, toggles)))
        .collect()
}

fn set(installed: Installed, cx: &mut App) {
    if cx.try_global::<Installed>() == Some(&installed) {
        return;
    }
    cx.set_menus(bar_with(&installed.recent, installed.toggles));
    cx.set_global(installed);
}

/// Registers the menu bar. Call again when the recent files change.
pub(crate) fn install(recent: &[PathBuf], cx: &mut App) {
    let toggles = ToggleState::read(cx);
    set(
        Installed {
            recent: recent.to_vec(),
            toggles,
        },
        cx,
    );
}

/// Rebuilds the menu bar when a switch with a check mark changed.
pub(crate) fn refresh_toggles(cx: &mut App) {
    let toggles = ToggleState::read(cx);
    let recent = cx
        .try_global::<Installed>()
        .map(|installed| installed.recent.clone())
        .unwrap_or_default();
    set(Installed { recent, toggles }, cx);
}

/// The menu bar with every switch off. The command palette and the shortcuts
/// sheet read it.
pub(crate) fn bar(recent: &[PathBuf]) -> Vec<Menu> {
    bar_with(recent, ToggleState::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(menu: &Menu) -> Vec<String> {
        menu.items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, .. } => {
                    Some(name.split(KEY_OPEN).next().unwrap_or_default().to_owned())
                }
                MenuItem::Submenu(menu) => Some(menu.name.to_string()),
                MenuItem::Separator | MenuItem::SystemMenu(_) => None,
            })
            .collect()
    }

    fn spec_labels(spec: &MenuSpec) -> Vec<String> {
        spec.entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item(item) => Some(item.label.to_owned()),
                MenuEntry::Submenu(menu) => Some(menu.label.to_owned()),
                MenuEntry::RecentProjects(name) => Some((*name).to_owned()),
                MenuEntry::Separator => None,
            })
            .collect()
    }

    /// The toolbar menu (`studio_panels` `toolbar/component/menu.rs`) has no
    /// strings of its own: it walks `MAIN_MENU`, as this bar does. Its popup
    /// items are private to gpui-component, so the shared spec is the check.
    #[test]
    fn native_bar_and_toolbar_menu_share_one_spec() {
        let toolbar = &MAIN_MENU;
        let bar = bar(&[]);
        assert_eq!(bar[0].name.as_ref(), APP_MENU);
        let names: Vec<&str> = bar[1..].iter().map(|menu| menu.name.as_ref()).collect();
        assert_eq!(
            names,
            [
                "File", "Edit", "Add", "Patterns", "View", "Options", "Tools", "Help"
            ]
        );
        assert_eq!(bar.len(), toolbar.len() + 1);
        for (native, spec) in bar[1..].iter().zip(toolbar) {
            assert_eq!(labels(native), spec_labels(spec), "{}", spec.label);
        }
    }

    #[test]
    fn switches_carry_check_marks() {
        let toggles = ToggleState {
            metronome: true,
            snap: true,
            ..ToggleState::default()
        };
        let bar = bar_with(&[], toggles);
        let options = bar
            .iter()
            .find(|menu| menu.name.as_ref() == "Options")
            .map(|menu| &menu.items)
            .unwrap();
        let checked = |name: &str| {
            options.iter().any(|item| {
                matches!(item, MenuItem::Action { name: n, .. } if n.starts_with(name))
                    && item.is_checked()
            })
        };
        assert!(checked("Metronome"));
        assert!(checked("Snap to grid"));
        assert!(!checked("Song mode"));
        assert!(!checked("Typing keyboard to piano"));
    }

    #[test]
    fn browser_key_text_matches_the_binding_label() {
        let bar = bar(&[]);
        let view = bar
            .iter()
            .find(|menu| menu.name.as_ref() == "View")
            .unwrap();
        assert!(view.items.iter().any(|item| matches!(
            item,
            MenuItem::Action { name, .. }
                if name.starts_with("Browser") && name.contains(studio_ui::bindings::BROWSER_KEY_LABEL)
        )));
    }

    #[test]
    fn labels_use_ascii_dots() {
        for menu in bar(&[]) {
            assert!(!menu.name.contains('\u{2026}'));
            for name in labels(&menu) {
                assert!(!name.contains('\u{2026}'), "{name}");
            }
        }
    }
}
