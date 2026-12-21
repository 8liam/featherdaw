//! Builds the add-instrument and add-effect menus.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{App, Context, Window};
use studio_host_common::PluginFormat;
use studio_plugin::{ProcessorId, ProcessorKind, Registry};

use super::config::{NOT_INSTALLED, UNKNOWN_VENDOR};

/// Runs with the picked processor's id and name.
pub(crate) type OnPick = Rc<dyn Fn(ProcessorId, String, &mut Window, &mut App)>;

pub(crate) type Entries = Vec<(ProcessorId, String)>;

/// Processors of one kind: built-ins, then plugins by format and vendor.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Groups {
    pub(crate) builtins: Entries,
    pub(crate) formats: BTreeMap<PluginFormat, BTreeMap<String, Entries>>,
}

/// Groups the registry's processors of `kind`. Plugins are sorted by name.
pub(crate) fn group(registry: &Registry, kind: ProcessorKind) -> Groups {
    let mut groups = Groups::default();
    for info in registry.list_kind(kind) {
        let entry = (info.id.clone(), info.name.clone());
        match PluginFormat::of_id(&info.id) {
            None => groups.builtins.push(entry),
            Some(format) => {
                let vendor = if info.vendor.trim().is_empty() {
                    UNKNOWN_VENDOR.to_owned()
                } else {
                    info.vendor.clone()
                };
                groups
                    .formats
                    .entry(format)
                    .or_default()
                    .entry(vendor)
                    .or_default()
                    .push(entry);
            }
        }
    }
    for entries in groups.formats.values_mut().flat_map(BTreeMap::values_mut) {
        entries.sort_by_key(|entry| entry.1.to_lowercase());
    }
    groups
}

fn items(menu: PopupMenu, entries: &Entries, on_pick: &OnPick) -> PopupMenu {
    entries.iter().fold(menu, |menu, (id, name)| {
        let (id, name, on_pick) = (id.clone(), name.clone(), Rc::clone(on_pick));
        menu.item(
            PopupMenuItem::new(name.clone())
                .on_click(move |_, window, cx| on_pick(id.clone(), name.clone(), window, cx)),
        )
    })
}

/// Adds every processor of `kind`: built-ins as items, then a submenu per
/// plugin format holding a submenu per vendor.
pub(crate) fn add_processors(
    menu: PopupMenu,
    registry: &Registry,
    kind: ProcessorKind,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Groups { builtins, formats } = group(registry, kind);
    let mut menu = items(menu, &builtins, &on_pick);
    if !formats.is_empty() {
        menu = menu.separator();
    }
    for (format, vendors) in formats {
        let on_pick = Rc::clone(&on_pick);
        menu = menu.submenu(format.label(), window, cx, move |menu, window, cx| {
            vendors.iter().fold(menu, |menu, (vendor, entries)| {
                let entries = entries.clone();
                let on_pick = Rc::clone(&on_pick);
                menu.submenu(vendor.clone(), window, cx, move |menu, _, _| {
                    items(menu, &entries, &on_pick)
                })
            })
        });
    }
    menu
}

/// The name shown for a processor the registry lacks.
pub(crate) fn missing_name(id: &ProcessorId) -> String {
    format!("{id} {NOT_INSTALLED}")
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
