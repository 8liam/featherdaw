//! Builds the command list from the menu bar and the keymap, so neither the
//! palette nor the sheet keeps a list of its own.

use gpui::{Action, KeyBinding, Keymap, Menu, MenuItem, SharedString, is_no_action};

use super::config::*;
use super::keys::{binding_label, canonical_keys};
use super::types::{CommandInfo, ShortcutGroup, ShortcutRow};
use crate::menus::FromMenu;

/// The action a menu item stands for. Keys bind the inner action of a
/// `FromMenu`, so lookups and dispatch use that one.
fn unwrap_menu(action: &dyn Action) -> Box<dyn Action> {
    action
        .as_any()
        .downcast_ref::<FromMenu>()
        .map_or_else(|| action.boxed_clone(), FromMenu::action)
}

/// A menu label without its trailing dots and hand-written key.
fn clean_label(name: &str) -> &str {
    let name = name.split(MENU_KEY_SUFFIX).next().unwrap_or(name);
    name.trim_end_matches(MENU_ELLIPSIS).trim_end()
}

fn walk(items: &[MenuItem], area: &SharedString, path: &[&str], out: &mut Vec<CommandInfo>) {
    for item in items {
        match item {
            MenuItem::Action {
                name,
                action,
                disabled,
                ..
            } => {
                let mut label: Vec<&str> = path.to_vec();
                label.push(clean_label(name));
                out.push(CommandInfo {
                    label: label.join(PATH_SEPARATOR).into(),
                    area: area.clone(),
                    action: unwrap_menu(action.as_ref()),
                    shortcut: None,
                    disabled: *disabled,
                });
            }
            MenuItem::Submenu(menu) => {
                let mut deeper = path.to_vec();
                deeper.push(clean_label(&menu.name));
                walk(&menu.items, area, &deeper, out);
            }
            MenuItem::Separator | MenuItem::SystemMenu(_) => {}
        }
    }
}

fn menu_commands(menus: &[Menu]) -> Vec<CommandInfo> {
    let mut out = Vec::new();
    for menu in menus {
        let area = SharedString::from(clean_label(&menu.name).to_owned());
        walk(&menu.items, &area, &[], &mut out);
    }
    out
}

fn namespace(action: &dyn Action) -> &'static str {
    let name = action.name();
    name.split_once(NAMESPACE_SEPARATOR)
        .map_or(name, |(namespace, _)| namespace)
}

/// `SelectDrawTool` reads as `Select draw tool`.
fn humanize(type_name: &str) -> String {
    let mut out = String::new();
    for (index, c) in type_name.chars().enumerate() {
        if c == '_' {
            out.push(' ');
        } else if index > 0 && c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn area_of(action: &dyn Action) -> SharedString {
    let namespace = namespace(action);
    AREAS
        .iter()
        .find(|(name, _)| *name == namespace)
        .map_or_else(|| humanize(namespace).into(), |(_, area)| (*area).into())
}

/// Whether a canonical key matches a label pattern, where `#` stands for any digit.
fn key_matches(pattern: &str, key: &str) -> bool {
    match pattern.strip_suffix(DIGIT_WILDCARD) {
        Some(prefix) => key
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit())),
        None => pattern == key,
    }
}

/// The label of a bound action. Enum actions share one name, so their
/// overrides match on the key.
fn label_of(binding: &KeyBinding) -> SharedString {
    let action = binding.action();
    let name = action.name();
    let key = canonical_keys(binding);
    LABELS
        .iter()
        .find(|(action_name, pattern, _)| {
            *action_name == name && (pattern.is_empty() || key_matches(pattern, &key))
        })
        .map_or_else(
            || {
                let type_name = name
                    .rsplit_once(NAMESPACE_SEPARATOR)
                    .map_or(name, |(_, type_name)| type_name);
                humanize(type_name).into()
            },
            |(_, _, label)| (*label).into(),
        )
}

fn keys_for(keymap: &Keymap, action: &dyn Action) -> Option<SharedString> {
    let mut keys: Vec<String> = Vec::new();
    for binding in keymap.bindings_for_action(action) {
        let label = binding_label(binding);
        if !keys.contains(&label) {
            keys.push(label);
        }
    }
    (!keys.is_empty()).then(|| keys.join(KEY_SEPARATOR).into())
}

/// Every command: the menu items first, then the bound actions no menu lists.
/// `skip` leaves out actions that make no sense to run from the palette.
pub(crate) fn commands(
    menus: &[Menu],
    bindings: Vec<KeyBinding>,
    skip: &[&str],
) -> Vec<CommandInfo> {
    let mut list = menu_commands(menus);
    let in_menus: Vec<&'static str> = list.iter().map(|command| command.action.name()).collect();
    let keymap = Keymap::new(bindings);
    for binding in keymap.bindings() {
        let action = binding.action();
        if is_no_action(action) {
            continue;
        }
        let known = in_menus.contains(&action.name())
            || list.iter().any(|command| command.action.partial_eq(action));
        if !known {
            list.push(CommandInfo {
                label: label_of(binding),
                area: area_of(action),
                action: action.boxed_clone(),
                shortcut: None,
                disabled: false,
            });
        }
    }
    list.retain(|command| !skip.contains(&command.action.name()));
    for command in &mut list {
        command.shortcut = keys_for(&keymap, command.action.as_ref());
    }
    list
}

/// Every binding, grouped by area in menu bar order. Keys for the same command
/// share a row.
pub(crate) fn shortcut_groups(menus: &[Menu], bindings: &[KeyBinding]) -> Vec<ShortcutGroup> {
    let listed = menu_commands(menus);
    let mut groups: Vec<ShortcutGroup> = menus
        .iter()
        .map(|menu| ShortcutGroup {
            area: clean_label(&menu.name).to_owned().into(),
            rows: Vec::new(),
        })
        .collect();
    for binding in bindings {
        let action = binding.action();
        if is_no_action(action) {
            continue;
        }
        let (area, label) = listed
            .iter()
            .find(|command| command.action.partial_eq(action))
            .map_or_else(
                || (area_of(action), label_of(binding)),
                |command| (command.area.clone(), command.label.clone()),
            );
        let keys = binding_label(binding);
        let index = groups
            .iter()
            .position(|group| group.area == area)
            .unwrap_or_else(|| {
                groups.push(ShortcutGroup {
                    area,
                    rows: Vec::new(),
                });
                groups.len() - 1
            });
        let rows = &mut groups[index].rows;
        match rows.iter_mut().find(|row| row.label == label) {
            Some(row) if row.keys.split(KEY_SEPARATOR).any(|known| known == keys) => {}
            Some(row) => row.keys = format!("{}{KEY_SEPARATOR}{keys}", row.keys).into(),
            None => rows.push(ShortcutRow {
                keys: keys.into(),
                label,
            }),
        }
    }
    groups.retain(|group| !group.rows.is_empty());
    groups
}

/// The rows that contain every word of `query` in their label, keys or area.
pub(crate) fn matching_shortcuts(groups: &[ShortcutGroup], query: &str) -> Vec<ShortcutGroup> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    groups
        .iter()
        .map(|group| ShortcutGroup {
            area: group.area.clone(),
            rows: group
                .rows
                .iter()
                .filter(|row| {
                    let text = format!("{} {} {}", row.label, row.keys, group.area).to_lowercase();
                    words.iter().all(|word| text.contains(word))
                })
                .cloned()
                .collect(),
        })
        .filter(|group| !group.rows.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use studio_state::actions;

    use super::*;
    use crate::{keymap, menus};

    fn primary(key: &str) -> String {
        let modifier = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        format!("{modifier}+{key}")
    }

    fn find<'a>(list: &'a [CommandInfo], action: &dyn Action) -> &'a CommandInfo {
        list.iter()
            .find(|command| command.action.partial_eq(action))
            .unwrap()
    }

    #[test]
    fn menu_items_carry_their_keymap_shortcut() {
        let list = commands(&menus::bar(&[]), keymap::key_bindings(), &[]);
        let save = find(&list, &actions::Save);
        assert_eq!(save.label.as_ref(), "Save");
        assert_eq!(save.area.as_ref(), "File");
        assert_eq!(save.shortcut.as_deref(), Some(primary("S").as_str()));
        let midi_export = find(&list, &actions::ExportMidi);
        assert_eq!(
            midi_export.shortcut.as_deref(),
            Some(primary("Shift+M").as_str())
        );
        // A FromMenu item runs and shows the inner action.
        let playlist = find(&list, &actions::TogglePlaylist);
        assert_eq!(playlist.label.as_ref(), "Playlist");
        assert_eq!(playlist.shortcut.as_deref(), Some("F5"));
        let plugins = find(&list, &menus::ShowPlugins);
        assert_eq!(plugins.label.as_ref(), "Manage plugins");
        assert_eq!(plugins.area.as_ref(), "Add");
        assert_eq!(plugins.shortcut.as_deref(), None);
        // F8 is the plugin picker; Linux keeps it for the browser.
        let picker = find(&list, &menus::ShowPluginPicker);
        assert_eq!(picker.label.as_ref(), "Plugin picker");
        let f8 = (!cfg!(target_os = "linux")).then_some("F8");
        assert_eq!(picker.shortcut.as_deref(), f8);
        // F10 and F11 open the settings window on their own tabs.
        let midi = find(
            &list,
            &actions::OpenSettings {
                tab: studio_state::SettingsTab::Midi,
            },
        );
        assert_eq!(midi.label.as_ref(), "MIDI settings");
        assert_eq!(midi.shortcut.as_deref(), Some("F10"));
        let info = find(
            &list,
            &actions::OpenSettings {
                tab: studio_state::SettingsTab::Info,
            },
        );
        assert_eq!(info.label.as_ref(), "Project info");
        assert_eq!(info.shortcut.as_deref(), Some("F11"));
    }

    #[test]
    fn bound_actions_without_a_menu_item_are_listed_once() {
        let list = commands(&menus::bar(&[]), keymap::key_bindings(), &[]);
        let record = find(&list, &actions::ToggleRecord);
        assert_eq!(record.label.as_ref(), "Arm recording");
        assert_eq!(record.area.as_ref(), "General");
        assert_eq!(
            list.iter()
                .filter(|command| command.action.partial_eq(&actions::Save))
                .count(),
            1
        );
        assert!(list.iter().all(|command| !command.label.is_empty()));
    }

    #[test]
    fn skipped_actions_are_left_out_and_missing_recent_files_are_disabled() {
        let missing = PathBuf::from("/no/such/folder/song.osp");
        let list = commands(
            &menus::bar(std::slice::from_ref(&missing)),
            keymap::key_bindings(),
            &[actions::Save.name()],
        );
        assert!(list.iter().all(|c| !c.action.partial_eq(&actions::Save)));
        let recent = find(&list, &actions::OpenRecent { index: 0 });
        assert_eq!(recent.label.as_ref(), "Recent projects > song.osp");
        assert!(recent.disabled);
        // Key-only recent entries do not repeat the menu's.
        assert!(
            list.iter()
                .all(|c| c.label.as_ref() != "Open a recent project")
        );
    }

    #[test]
    fn enum_actions_get_labels_by_key() {
        let groups = shortcut_groups(&menus::bar(&[]), &keymap::key_bindings());
        let rack = groups
            .iter()
            .find(|group| group.area.as_ref() == "Channel rack")
            .unwrap();
        let labels: Vec<&str> = rack.rows.iter().map(|row| row.label.as_ref()).collect();
        for label in [
            "Mute channel",
            "Solo channel",
            "Select channel above",
            "Paste steps",
        ] {
            assert!(
                labels.contains(&label),
                "{label} is missing from {labels:?}"
            );
        }
        assert!(!labels.contains(&"Rack command"), "{labels:?}");
    }

    #[test]
    fn the_sheet_lists_every_binding() {
        let bindings = keymap::key_bindings();
        let groups = shortcut_groups(&menus::bar(&[]), &bindings);
        for binding in &bindings {
            if is_no_action(binding.action()) {
                continue;
            }
            let keys = binding_label(binding);
            let label = listed_label(binding);
            assert!(
                groups.iter().flat_map(|group| &group.rows).any(|row| {
                    row.label == label && row.keys.split(KEY_SEPARATOR).any(|k| k == keys)
                }),
                "{keys} for {:?} is missing",
                binding.action()
            );
        }
        let areas: Vec<&str> = groups.iter().map(|group| group.area.as_ref()).collect();
        let at = |area: &str| areas.iter().position(|known| *known == area);
        assert!(
            at("File") < at("Edit") && at("Edit") < at("General"),
            "{areas:?}"
        );
        for area in ["Channel rack", "Playlist", "Piano roll", "Mixer", "Browser"] {
            assert!(areas.contains(&area), "{area} is missing from {areas:?}");
        }
    }

    #[test]
    fn the_sheet_is_searched_by_label_key_and_area() {
        let groups = shortcut_groups(&menus::bar(&[]), &keymap::key_bindings());
        let found = |query: &str| -> Vec<(SharedString, SharedString)> {
            matching_shortcuts(&groups, query)
                .into_iter()
                .flat_map(|group| {
                    group
                        .rows
                        .into_iter()
                        .map(move |row| (group.area.clone(), row.label))
                })
                .collect()
        };
        let mute = ("Channel rack".into(), "Mute channel".into());
        assert!(found("mute").contains(&mute));
        assert!(found("RACK mute").contains(&mute));
        assert!(found("f9").iter().any(|(_, label)| label == "Mixer"));
        assert!(
            found("small steps")
                .iter()
                .all(|(area, _)| area == "Controls")
        );
        assert!(found("no such command").is_empty());
        assert_eq!(matching_shortcuts(&groups, " "), groups);
    }

    fn listed_label(binding: &KeyBinding) -> SharedString {
        menu_commands(&menus::bar(&[]))
            .into_iter()
            .find(|command| command.action.partial_eq(binding.action()))
            .map_or_else(|| label_of(binding), |command| command.label)
    }
}
