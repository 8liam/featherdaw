//! Building the row list and moving through it with the keyboard.

use std::path::{Path, PathBuf};

use gpui::{Context, ScrollStrategy, SharedString};
use studio_library::{
    BrowserLists, EntryId, EntryKind, ExpandedSet, LibraryIndex, SearchQuery, VisibleRow,
    save_lists,
};
use studio_plugin::ProcessorKind;
use studio_state::AppState;

use super::config::NO_CHANNEL;
use super::types::{Browser, BrowserRow, BrowserTab, Section};

/// What the tabs other than All list, gathered outside the library index.
pub(super) struct Sources<'a> {
    pub(super) lists: &'a BrowserLists,
    /// Sample paths of the open project.
    pub(super) project: &'a [PathBuf],
    /// Every preset in the index.
    pub(super) presets: &'a [EntryId],
    pub(super) plugins: &'a [(SharedString, ProcessorKind)],
}

/// The rows of `tab`. A typed query filters every tab.
pub(super) fn build_rows(
    tab: BrowserTab,
    index: &LibraryIndex,
    expanded: &ExpandedSet,
    query: &SearchQuery,
    sources: &Sources,
) -> Vec<BrowserRow> {
    match tab {
        BrowserTab::All => all_rows(index, expanded, query, sources.lists),
        BrowserTab::Project => flat_rows(
            index,
            query,
            sources
                .project
                .iter()
                .filter_map(|path| index.find_path(path)),
        ),
        BrowserTab::Presets => flat_rows(index, query, sources.presets.iter().copied()),
        BrowserTab::Starred => flat_rows(
            index,
            query,
            sources
                .lists
                .favorites
                .iter()
                .filter_map(|path| index.find_path(path)),
        ),
        BrowserTab::Plugins => plugin_rows(sources.plugins, query),
    }
}

/// Favorites and recent files above the tree, or the search results alone
/// while a query is typed.
fn all_rows(
    index: &LibraryIndex,
    expanded: &ExpandedSet,
    query: &SearchQuery,
    lists: &BrowserLists,
) -> Vec<BrowserRow> {
    let tree = index.visible_rows(expanded, Some(query));
    if !query.text.trim().is_empty() {
        return tree.into_iter().map(BrowserRow::Entry).collect();
    }
    let mut rows = Vec::new();
    for (section, paths) in [
        (Section::Favorites, &lists.favorites),
        (Section::Recent, &lists.recent),
    ] {
        let found: Vec<_> = paths
            .iter()
            .filter_map(|path| index.find_path(path))
            .map(|entry| {
                BrowserRow::Entry(VisibleRow {
                    entry,
                    depth: 1,
                    expanded: false,
                })
            })
            .collect();
        if !found.is_empty() {
            rows.push(BrowserRow::Header(section));
            rows.extend(found);
        }
    }
    rows.extend(tree.into_iter().map(BrowserRow::Entry));
    rows
}

/// Entries without nesting, filtered by name, each listed once.
fn flat_rows(
    index: &LibraryIndex,
    query: &SearchQuery,
    entries: impl Iterator<Item = EntryId>,
) -> Vec<BrowserRow> {
    let mut seen = std::collections::HashSet::new();
    entries
        .filter(|id| seen.insert(*id))
        .filter(|id| {
            index
                .entry(*id)
                .is_some_and(|entry| matches(&entry.name, query))
        })
        .map(|entry| {
            BrowserRow::Entry(VisibleRow {
                entry,
                depth: 0,
                expanded: false,
            })
        })
        .collect()
}

/// Instruments, then effects, each under its title.
fn plugin_rows(plugins: &[(SharedString, ProcessorKind)], query: &SearchQuery) -> Vec<BrowserRow> {
    let mut rows = Vec::new();
    for (section, kind) in [
        (Section::Instruments, ProcessorKind::Instrument),
        (Section::Effects, ProcessorKind::Effect),
    ] {
        let found: Vec<_> = plugins
            .iter()
            .enumerate()
            .filter(|(_, (name, of))| *of == kind && matches(name, query))
            .map(|(ix, _)| BrowserRow::Plugin(ix))
            .collect();
        if !found.is_empty() {
            rows.push(BrowserRow::Header(section));
            rows.extend(found);
        }
    }
    rows
}

/// Whether `name` holds every word of the query, ignoring case.
fn matches(name: &str, query: &SearchQuery) -> bool {
    let name = name.to_lowercase();
    query
        .text
        .split_whitespace()
        .all(|word| name.contains(&word.to_lowercase()))
}

/// Every preset under the browser folders, found by opening all folders.
pub(super) fn all_presets(index: &LibraryIndex) -> Vec<EntryId> {
    let mut expanded = ExpandedSet::default();
    loop {
        let rows = index.visible_rows(&expanded, None);
        let opened = expanded.len();
        expanded.extend(rows.iter().map(|row| row.entry).filter(|id| {
            index
                .entry(*id)
                .is_some_and(|entry| entry.kind == EntryKind::Folder)
        }));
        if expanded.len() == opened {
            return rows
                .into_iter()
                .map(|row| row.entry)
                .filter(|id| {
                    index
                        .entry(*id)
                        .is_some_and(|entry| entry.kind == EntryKind::Preset)
                })
                .collect();
        }
    }
}

/// The next entry row after (or before) `from`, skipping section titles.
pub(super) fn step(rows: &[BrowserRow], from: Option<usize>, forward: bool) -> Option<usize> {
    let is_entry = |ix: &usize| rows.get(*ix).and_then(|row| row.entry()).is_some();
    match (from, forward) {
        (None, true) => (0..rows.len()).find(is_entry),
        (None, false) => (0..rows.len()).rev().find(is_entry),
        (Some(from), true) => (from + 1..rows.len()).find(is_entry),
        (Some(from), false) => (0..from.min(rows.len())).rev().find(is_entry),
    }
}

impl Browser {
    /// Row of the keyboard cursor, falling back to the first row showing the selection.
    pub(super) fn cursor_row(&self) -> Option<usize> {
        self.cursor
            .filter(|ix| {
                self.rows
                    .get(*ix)
                    .and_then(|row| row.entry())
                    .is_some_and(|row| Some(row.entry) == self.selected)
            })
            .or_else(|| {
                let selected = self.selected?;
                self.rows
                    .iter()
                    .position(|row| row.entry().is_some_and(|row| row.entry == selected))
            })
    }

    /// Moves the cursor one row and auditions the file under it.
    pub(super) fn move_cursor(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(ix) = step(&self.rows, self.cursor_row(), forward) else {
            return;
        };
        let Some(row) = self.rows[ix].entry() else {
            return;
        };
        self.cursor = Some(ix);
        self.selected = Some(row.entry);
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        self.preview(row.entry, false, cx);
        cx.notify();
    }

    /// Opens or closes the folder under the cursor. Closing on a file or a
    /// closed folder moves to its parent folder.
    pub(super) fn set_folder_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.cursor_row() else {
            return;
        };
        let Some(row) = self.rows[ix].entry() else {
            return;
        };
        let index = AppState::global(cx).library.read(cx).index();
        let Some(entry) = index.entry(row.entry) else {
            return;
        };
        if entry.kind == EntryKind::Folder && row.expanded != open {
            if open {
                self.expanded.insert(row.entry);
            } else {
                self.expanded.remove(&row.entry);
            }
            self.cursor = Some(ix);
            self.refresh_rows(cx);
        } else if !open && let Some(parent) = entry.parent {
            let parent_row = self.rows[..ix]
                .iter()
                .rposition(|row| row.entry().is_some_and(|row| row.entry == parent));
            if let Some(parent_row) = parent_row {
                self.cursor = Some(parent_row);
                self.selected = Some(parent);
                self.scroll
                    .scroll_to_item(parent_row, ScrollStrategy::Nearest);
                cx.notify();
            }
        }
    }

    /// Enter: toggles a folder, loads a sample into the selected channel,
    /// opens a preset or a project.
    pub(super) fn activate(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.cursor_row() else {
            return;
        };
        let Some(row) = self.rows[ix].entry() else {
            return;
        };
        let index = AppState::global(cx).library.read(cx).index();
        let Some(kind) = index.entry(row.entry).map(|entry| entry.kind) else {
            return;
        };
        self.visit(row.entry, cx);
        if kind == EntryKind::Folder {
            if !self.expanded.remove(&row.entry) {
                self.expanded.insert(row.entry);
            }
            self.cursor = Some(ix);
            self.refresh_rows(cx);
        } else {
            self.load_entry(row.entry, cx);
        }
    }

    /// Loads a file: a sample into the selected channel, a preset into the
    /// project, or opens a project. Folders are ignored.
    pub(super) fn load_entry(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let Some(entry) = app.library.read(cx).index().entry(id) else {
            return;
        };
        let (kind, path) = (entry.kind, entry.path.clone());
        let name = entry.name.clone();
        match kind {
            EntryKind::Folder => {}
            EntryKind::Audio(_) => {
                let Some(&channel) = app.workspace.read(cx).selected_channels.first() else {
                    Self::hint(NO_CHANNEL, cx);
                    return;
                };
                self.remember(&path, cx);
                crate::channel_rack::channel_row::assign_sample(
                    crate::channel_rack::channel_row::SampleTarget::Channel(channel),
                    path,
                    name.into(),
                    cx,
                );
            }
            EntryKind::Preset => self.open_preset(&path, cx),
            EntryKind::Project => studio_state::actions::request_open(path, cx),
        }
    }

    /// Stars or unstars a file and saves the lists.
    pub(super) fn toggle_favorite(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.lists.toggle_favorite(path);
        self.save_lists(cx);
        self.refresh_rows(cx);
    }

    /// Adds a file to the recent list and saves it.
    pub(super) fn remember(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.lists.push_recent(path) {
            self.save_lists(cx);
            // The recent rows sit above the tree, so the cursor row shifts.
            self.cursor = None;
            self.refresh_rows(cx);
        }
    }

    fn save_lists(&self, cx: &mut Context<Self>) {
        if let Err(error) = save_lists(&self.lists) {
            tracing::warn!(%error, "could not save the browser lists");
            Self::hint(error, cx);
        }
    }

    /// Whether `path` is starred.
    pub(super) fn is_favorite(&self, path: &Path) -> bool {
        self.lists.is_favorite(path)
    }
}

#[cfg(test)]
mod tests {

    use studio_library::{AudioFormat, LibraryEntry, LibraryFolderId, ScanBatch, SearchQuery};

    use super::*;

    fn index() -> LibraryIndex {
        let audio = EntryKind::Audio(AudioFormat::Wav);
        let entry = |id: u32, parent: Option<u32>, name: &str, kind| LibraryEntry {
            id: EntryId(id),
            parent: parent.map(EntryId),
            name: name.into(),
            kind,
            path: PathBuf::from(format!("/lib/{name}")),
        };
        let mut index = LibraryIndex::default();
        index.apply_batch(ScanBatch {
            folder: LibraryFolderId(0),
            entries: vec![
                entry(0, None, "Packs", EntryKind::Folder),
                entry(1, Some(0), "Drums", EntryKind::Folder),
                entry(2, Some(1), "Kick.wav", audio),
                entry(3, Some(1), "Snare.wav", audio),
                entry(4, Some(0), "Pad.ospreset", EntryKind::Preset),
                entry(5, Some(0), "Song.osp", EntryKind::Project),
            ],
        });
        index
    }

    fn query(text: &str) -> SearchQuery {
        SearchQuery { text: text.into() }
    }

    fn sources(lists: &BrowserLists) -> Sources<'_> {
        Sources {
            lists,
            project: &[],
            presets: &[],
            plugins: &[],
        }
    }

    fn ids(rows: &[BrowserRow]) -> Vec<u32> {
        rows.iter()
            .filter_map(|row| row.entry().map(|row| row.entry.0))
            .collect()
    }

    #[test]
    fn presets_tab_finds_presets_in_closed_folders() {
        let index = index();
        let presets = all_presets(&index);
        assert_eq!(presets, [EntryId(4)]);
        let lists = BrowserLists::default();
        let sources = Sources {
            presets: &presets,
            ..sources(&lists)
        };
        let rows = |text: &str| {
            build_rows(
                BrowserTab::Presets,
                &index,
                &ExpandedSet::default(),
                &query(text),
                &sources,
            )
        };
        assert_eq!(ids(&rows("")), [4]);
        assert!(ids(&rows("kick")).is_empty());
    }

    #[test]
    fn project_and_starred_tabs_list_known_files_once() {
        let index = index();
        let mut lists = BrowserLists::default();
        lists.toggle_favorite(Path::new("/lib/Snare.wav"));
        let project = [
            PathBuf::from("/lib/Kick.wav"),
            PathBuf::from("/elsewhere/Clap.wav"),
            PathBuf::from("/lib/Kick.wav"),
        ];
        let sources = Sources {
            project: &project,
            ..sources(&lists)
        };
        let rows = |tab| build_rows(tab, &index, &ExpandedSet::default(), &query(""), &sources);
        assert_eq!(ids(&rows(BrowserTab::Project)), [2]);
        assert_eq!(ids(&rows(BrowserTab::Starred)), [3]);
    }

    #[test]
    fn plugins_tab_groups_instruments_then_effects() {
        let index = index();
        let lists = BrowserLists::default();
        let plugins = [
            (SharedString::from("Reverb"), ProcessorKind::Effect),
            (SharedString::from("Synth"), ProcessorKind::Instrument),
        ];
        let sources = Sources {
            plugins: &plugins,
            ..sources(&lists)
        };
        let rows = |text: &str| {
            build_rows(
                BrowserTab::Plugins,
                &index,
                &ExpandedSet::default(),
                &query(text),
                &sources,
            )
        };
        assert_eq!(
            rows(""),
            [
                BrowserRow::Header(Section::Instruments),
                BrowserRow::Plugin(1),
                BrowserRow::Header(Section::Effects),
                BrowserRow::Plugin(0),
            ]
        );
        assert_eq!(
            rows("rev"),
            [BrowserRow::Header(Section::Effects), BrowserRow::Plugin(0)]
        );
    }

    #[test]
    fn sections_list_found_files_above_the_tree() {
        let index = index();
        let mut lists = BrowserLists::default();
        lists.toggle_favorite(Path::new("/lib/Snare.wav"));
        lists.toggle_favorite(Path::new("/lib/missing.wav"));
        lists.push_recent(Path::new("/lib/Kick.wav"));
        let rows = build_rows(
            BrowserTab::All,
            &index,
            &ExpandedSet::default(),
            &query(""),
            &sources(&lists),
        );
        let entry = |id| {
            BrowserRow::Entry(VisibleRow {
                entry: EntryId(id),
                depth: 1,
                expanded: false,
            })
        };
        assert_eq!(rows[0], BrowserRow::Header(Section::Favorites));
        assert_eq!(rows[1], entry(3));
        assert_eq!(rows[2], BrowserRow::Header(Section::Recent));
        assert_eq!(rows[3], entry(2));
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn search_hides_sections_and_filters_every_file_kind() {
        let index = index();
        let mut lists = BrowserLists::default();
        lists.toggle_favorite(Path::new("/lib/Snare.wav"));
        let ids = |text: &str| -> Vec<u32> {
            build_rows(
                BrowserTab::All,
                &index,
                &ExpandedSet::default(),
                &query(text),
                &sources(&lists),
            )
            .into_iter()
            .filter_map(|row| row.entry().map(|row| row.entry.0))
            .collect()
        };
        assert_eq!(ids("DRUMS"), [2, 3]);
        assert_eq!(ids("pad"), [4]);
        assert_eq!(ids("song"), [5]);
        assert_eq!(ids("packs kick"), [2]);
        assert!(ids("drums pad").is_empty());
    }

    #[test]
    fn step_skips_section_titles() {
        let row = |id| {
            BrowserRow::Entry(VisibleRow {
                entry: EntryId(id),
                depth: 0,
                expanded: false,
            })
        };
        let rows = [
            BrowserRow::Header(Section::Favorites),
            row(1),
            BrowserRow::Header(Section::Recent),
            row(2),
        ];
        assert_eq!(step(&rows, None, true), Some(1));
        assert_eq!(step(&rows, Some(1), true), Some(3));
        assert_eq!(step(&rows, Some(3), true), None);
        assert_eq!(step(&rows, Some(3), false), Some(1));
        assert_eq!(step(&rows, Some(1), false), None);
        assert_eq!(step(&rows, None, false), Some(3));
    }
}
