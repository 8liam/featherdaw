//! Dialog strings and sizes.

use studio_ui::bindings::BROWSER_KEY_LABEL;

use super::types::Section;
use crate::keymap::PANIC_LABEL;

pub(super) const UNSAVED_TITLE: &str = "Save changes?";
pub(super) const UNSAVED_BODY: &str = "This project has unsaved changes.";
pub(super) const SAVE: &str = "Save";
pub(super) const DISCARD: &str = "Discard";
pub(super) const CANCEL: &str = "Cancel";
pub(super) const RENAME: &str = "Rename";

pub(super) const HELP_TITLE: &str = "Keyboard shortcuts";
pub(super) const HELP_WIDTH: f32 = 720.0;
pub(super) const HELP_HEIGHT: f32 = 480.0;
pub(super) const HELP_KEY_WIDTH: f32 = 180.0;
#[cfg(target_os = "macos")]
pub(super) const HELP_NOTES: [&str; 3] = [
    "On Mac laptops F-keys need fn, unless System Settings uses them as standard function keys.",
    "Home is fn+left, PgUp and PgDown are fn+up and fn+down, Delete is fn+delete.",
    "Spotlight takes Cmd+Space first unless its shortcut is changed.",
];

#[cfg(not(target_os = "macos"))]
pub(super) const HELP_NOTES: [&str; 0] = [];

#[cfg(target_os = "macos")]
const SNAP_KEY: &str = "Delete";
#[cfg(not(target_os = "macos"))]
const SNAP_KEY: &str = "Backspace";

#[cfg(target_os = "macos")]
const CLONE_DELETE_KEYS: &str = "Opt+C / Opt+fn+Delete";
#[cfg(not(target_os = "macos"))]
const CLONE_DELETE_KEYS: &str = "Alt+C / Alt+Delete";

#[cfg(target_os = "macos")]
const DELETE_KEY: &str = "fn+Delete";
#[cfg(not(target_os = "macos"))]
const DELETE_KEY: &str = "Delete";

#[cfg(target_os = "macos")]
const HOME_ZOOM_KEYS: &str = "fn+Left / fn+Up, Down";
#[cfg(not(target_os = "macos"))]
const HOME_ZOOM_KEYS: &str = "Home / PgUp, PgDown";

pub(super) const SECTIONS: [Section; 6] = [
    (
        "Transport and files",
        &[
            ("Space", "Play or stop"),
            ("Cmd+Space", "Play or pause"),
            ("L", "Pattern or song mode"),
            ("Cmd+M", "Metronome"),
            ("R", "Arm recording (when typing keyboard to piano is off)"),
            ("Cmd+P", "Recording count-in"),
            ("F10", "Audio and MIDI settings"),
            (PANIC_LABEL, "Stop all sound"),
            ("Cmd+T", "Typing keyboard to piano"),
            ("Cmd+Z", "Undo or redo the last edit"),
            ("Cmd+Opt+Z / Cmd+Shift+Z", "Step back / redo"),
            ("Cmd+O / Cmd+S", "Open / save"),
            ("Cmd+Shift+S / Cmd+N", "Save as / save new version"),
            ("Cmd+R", "Export WAV"),
            ("Opt+1..9", "Open a recent project"),
            ("= / -", "Next / previous pattern"),
            ("Cmd+F4", "Next empty pattern"),
            ("Shift+Cmd+C / F2", "Clone / rename pattern"),
            (SNAP_KEY, "Snap on or off"),
        ],
    ),
    (
        "Windows",
        &[
            (
                "F5 / F6 / F7 / F9",
                "Playlist / channel rack / piano roll / mixer",
            ),
            (BROWSER_KEY_LABEL, "Browser"),
            ("Return", "Maximize or restore the playlist"),
            ("Esc / F12", "Close the focused panel / all panels"),
            ("Tab", "Next panel"),
            ("F1", "This list"),
        ],
    ),
    (
        "Channel rack",
        &[
            ("1..9, 0 / Cmd+1..0", "Mute / solo channel"),
            ("Up, Down / Opt+Up, Down", "Select / move channel"),
            (CLONE_DELETE_KEYS, "Clone / delete channels"),
            ("Cmd+L", "Route to free mixer tracks"),
            ("Cmd+C, X, V", "Copy, cut, paste steps"),
            ("Shift+Cmd+Left, Right", "Shift steps"),
            ("Cmd+Return", "Focus the playlist"),
        ],
    ),
    (
        "Playlist and piano roll",
        &[
            (
                "P B D E C T Z",
                "Draw, paint, delete, select, slice, mute, zoom",
            ),
            (DELETE_KEY, "Delete selection"),
            ("Cmd+A / Cmd+D / Cmd+B", "Select all / none / duplicate"),
            ("Cmd+C, X, V", "Copy, cut, paste"),
            ("Shift+arrows", "Move selection"),
            ("Opt+M / Opt+Shift+M", "Mute / unmute selection"),
            ("Shift+I", "Invert selection"),
            ("Shift+0..5", "Center and zoom presets"),
            (HOME_ZOOM_KEYS, "Song start / zoom in, out"),
            (
                "Opt+Left, Right / Shift+6",
                "Nudge a tick / fit notes (piano roll)",
            ),
            ("Cmd+Up, Down", "Playlist track / piano roll octave"),
            ("Cmd+Opt+Q / Shift+Q", "Quantize / quantize starts"),
            ("Cmd+L / Shift+Return", "Legato / velocity lane"),
            ("G / K", "Channel above / below (piano roll)"),
        ],
    ),
    (
        "Mixer",
        &[
            ("S", "Solo track"),
            ("F2", "Rename track"),
            ("Cmd+L", "Link selected channels"),
            ("Opt+Left, Right", "Move track"),
            ("Cmd+A", "Select all tracks"),
        ],
    ),
    (
        "Browser",
        &[
            ("Cmd+F / F3", "Search / next match"),
            ("Shift+Up, Down", "Step and preview"),
            ("Return", "Replace the channel's sample"),
            ("Cmd+Up", "Collapse all folders"),
            ("Opt+click", "Preview to the end"),
        ],
    ),
];
