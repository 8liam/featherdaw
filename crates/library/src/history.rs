//! Back and forward history of browser locations.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::config::MAX_BROWSE_HISTORY;

/// Locations the browser visited, by path so they survive a rescan.
///
/// Visiting a new location clears the forward list, as in a web browser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowseHistory {
    back: VecDeque<PathBuf>,
    current: Option<PathBuf>,
    forward: Vec<PathBuf>,
}

impl BrowseHistory {
    /// Records a visit to `path`. Visiting the current location does nothing.
    pub fn visit(&mut self, path: &Path) {
        if self.current.as_deref() == Some(path) {
            return;
        }
        if let Some(current) = self.current.replace(path.to_path_buf()) {
            self.back.push_back(current);
            if self.back.len() > MAX_BROWSE_HISTORY {
                self.back.pop_front();
            }
        }
        self.forward.clear();
    }

    /// Steps back and returns the new current location.
    pub fn back(&mut self) -> Option<&Path> {
        let previous = self.back.pop_back()?;
        if let Some(current) = self.current.replace(previous) {
            self.forward.push(current);
        }
        self.current.as_deref()
    }

    /// Steps forward and returns the new current location.
    pub fn forward(&mut self) -> Option<&Path> {
        let next = self.forward.pop()?;
        if let Some(current) = self.current.replace(next) {
            self.back.push_back(current);
        }
        self.current.as_deref()
    }

    /// Forgets a location that no longer exists, wherever it is in the history.
    pub fn forget(&mut self, path: &Path) {
        self.back.retain(|item| item != path);
        self.forward.retain(|item| item != path);
        if self.current.as_deref() == Some(path) {
            self.current = None;
        }
    }

    /// The current location.
    pub fn current(&self) -> Option<&Path> {
        self.current.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visited(paths: &[&str]) -> BrowseHistory {
        let mut history = BrowseHistory::default();
        for path in paths {
            history.visit(Path::new(path));
        }
        history
    }

    #[test]
    fn back_and_forward_retrace_visits() {
        let mut history = visited(&["/a", "/b", "/c"]);
        assert_eq!(history.back(), Some(Path::new("/b")));
        assert_eq!(history.back(), Some(Path::new("/a")));
        assert_eq!(history.back(), None);
        assert_eq!(history.forward(), Some(Path::new("/b")));
        assert_eq!(history.forward(), Some(Path::new("/c")));
        assert_eq!(history.forward(), None);
    }

    #[test]
    fn a_new_visit_clears_forward() {
        let mut history = visited(&["/a", "/b"]);
        history.back();
        history.visit(Path::new("/c"));
        assert_eq!(history.forward(), None);
        assert_eq!(history.back(), Some(Path::new("/a")));
    }

    #[test]
    fn repeat_visits_are_one_step() {
        let mut history = visited(&["/a", "/b", "/b"]);
        assert_eq!(history.back(), Some(Path::new("/a")));
        assert_eq!(history.back(), None);
    }

    #[test]
    fn back_keeps_the_newest_locations() {
        let mut history = BrowseHistory::default();
        for ix in 0..=MAX_BROWSE_HISTORY + 1 {
            history.visit(Path::new(&format!("/{ix}")));
        }
        let mut steps = 0;
        while history.back().is_some() {
            steps += 1;
        }
        assert_eq!(steps, MAX_BROWSE_HISTORY);
        assert_eq!(history.current(), Some(Path::new("/1")));
    }

    #[test]
    fn forget_drops_a_location_everywhere() {
        let mut history = visited(&["/a", "/b", "/a", "/c"]);
        history.forget(Path::new("/a"));
        assert_eq!(history.back(), Some(Path::new("/b")));
        assert_eq!(history.back(), None);
    }
}
