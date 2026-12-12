//! Backspace and Shift+Backspace step through visited locations.

use std::path::Path;

use gpui::{Context, ScrollStrategy};
use studio_library::EntryId;
use studio_state::AppState;

use super::types::{Browser, BrowserTab};

/// Which way to step through the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Back,
    Forward,
}

impl Browser {
    /// Records `id` as the current location.
    pub(super) fn visit(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let index = AppState::global(cx).library.read(cx).index();
        if let Some(entry) = index.entry(id) {
            self.history.visit(&entry.path);
        }
    }

    /// Moves to the previous or next location, skipping ones no longer scanned.
    pub(super) fn step_history(&mut self, step: Step, cx: &mut Context<Self>) {
        loop {
            let next = match step {
                Step::Back => self.history.back(),
                Step::Forward => self.history.forward(),
            };
            let Some(path) = next.map(Path::to_path_buf) else {
                return;
            };
            if let Some(id) = Self::find(&path, cx) {
                self.reveal(id, cx);
                return;
            }
            self.history.forget(&path);
        }
    }

    fn find(path: &Path, cx: &Context<Self>) -> Option<EntryId> {
        AppState::global(cx)
            .library
            .read(cx)
            .index()
            .find_entry(path)
    }

    /// Opens the folders above `id` in the All tab and selects its tree row.
    fn reveal(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let ancestors = AppState::global(cx).library.read(cx).index().ancestors(id);
        self.expanded.extend(ancestors);
        if self.tab == BrowserTab::All {
            self.refresh_rows(cx);
        } else {
            self.select_tab(BrowserTab::All, cx);
        }
        // The tree comes after the favorite and recent sections, so take the last match.
        let row = self
            .rows
            .iter()
            .rposition(|row| row.entry().is_some_and(|row| row.entry == id));
        self.selected = Some(id);
        self.cursor = row;
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// The current location, for tests.
    #[cfg(test)]
    pub(super) fn history_location(&self) -> Option<&Path> {
        self.history.current()
    }
}
