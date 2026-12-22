//! Plugin pump timing.

use std::time::Duration;

/// Idle rate while a plugin editor is open, about one display frame.
pub(super) const EDITOR_IDLE_INTERVAL: Duration = Duration::from_millis(16);
/// Idle rate with no editor open.
pub(super) const BACKGROUND_IDLE_INTERVAL: Duration = Duration::from_millis(250);
/// A plugin change outside a gesture is recorded once it has been still this
/// long, so a run of changes becomes one undo step.
pub(super) const COALESCE: Duration = Duration::from_millis(300);
/// Launch hook: a processor id whose editor opens on start, on a new
/// instrument channel or as an effect on insert 1.
pub(super) const OPEN_PLUGIN_ENV: &str = "FEATHERDAW_OPEN_PLUGIN";
/// Name of a channel the launch hook adds.
pub(super) const OPEN_PLUGIN_CHANNEL: &str = "Plugin";
/// Hint when a sandboxed plugin crashes.
pub(super) const CRASH_HINT: &str = "A plugin crashed. Its slot has a reload button.";
