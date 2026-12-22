//! Dialog strings and sizes.

pub(super) const UNSAVED_TITLE: &str = "Save changes?";
pub(super) const UNSAVED_BODY: &str = "This project has unsaved changes.";
pub(super) const SAVE: &str = "Save";
pub(super) const DISCARD: &str = "Discard";
pub(super) const CANCEL: &str = "Cancel";
pub(super) const RENAME: &str = "Rename";
/// Key that cycles the color while the rename dialog is open, as in FL.
pub(super) const RECOLOR_KEY: &str = "f2";

pub(super) const HELP_TITLE: &str = "Keyboard shortcuts";
pub(super) const HELP_WIDTH: f32 = 720.0;
pub(super) const HELP_HEIGHT: f32 = 480.0;
pub(super) const HELP_KEY_WIDTH: f32 = 220.0;
pub(super) const HELP_SEARCH: &str = "Search by command, key or panel";
pub(super) const HELP_NO_MATCH: &str = "No shortcut matches.";
/// What the bindings alone do not say.
pub(super) const HELP_NOTES: [&str; 2] = [
    "Once a button, knob or fader has the focus, Tab moves on, Enter presses it and Esc goes back to the panel.",
    "Shift+F10 opens the menu of the focused control.",
];
#[cfg(target_os = "macos")]
pub(super) const HELP_PLATFORM_NOTES: [&str; 3] = [
    "On Mac laptops F-keys need fn, unless System Settings uses them as standard function keys.",
    "Home is fn+left, PgUp and PgDown are fn+up and fn+down, Delete is fn+delete.",
    "Spotlight takes Cmd+Space first unless its shortcut is changed.",
];

#[cfg(not(target_os = "macos"))]
pub(super) const HELP_PLATFORM_NOTES: [&str; 0] = [];
