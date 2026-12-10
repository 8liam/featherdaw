//! Command catalog strings.

use super::types::LabelOverride;

/// Between the levels of a submenu path.
pub(super) const PATH_SEPARATOR: &str = " > ";
/// Menu labels carry their non-Cmd key after this, which the catalog drops in
/// favor of the keymap.
pub(super) const MENU_KEY_SUFFIX: &str = "  (";
/// Trailing dots of a menu label that opens a dialog.
pub(super) const MENU_ELLIPSIS: &str = "...";
/// Between two keys of one command.
pub(super) const KEY_SEPARATOR: &str = " / ";
/// Between the keystrokes of a chord.
pub(super) const CHORD_SEPARATOR: &str = " ";
/// Between a modifier and the key.
pub(super) const MODIFIER_JOIN: &str = "+";
/// Separates the namespace from the action type in an action name.
pub(super) const NAMESPACE_SEPARATOR: &str = "::";

/// Area of a binding that no menu lists, by action namespace.
pub(super) const AREAS: [(&str, &str); 7] = [
    ("studio", "General"),
    ("openstudio", "General"),
    ("Playlist", "Playlist"),
    ("PianoRoll", "Piano roll"),
    ("channel_rack", "Channel rack"),
    ("mixer", "Mixer"),
    ("browser", "Browser"),
];

/// Labels for actions whose type name reads badly.
pub(super) const LABELS: [LabelOverride; 22] = [
    ("studio::ToggleRecord", "", "Arm recording"),
    ("studio::ToggleCountIn", "", "Recording count-in"),
    ("studio::PlayPause", "", "Play or pause"),
    ("studio::CloseFocusedPanel", "", "Close the focused panel"),
    ("studio::CyclePanels", "", "Next panel"),
    ("studio::OpenRecent", "", "Open a recent project"),
    ("channel_rack::FocusPlaylist", "", "Focus the playlist"),
    ("channel_rack::RackCommand", "Mute", "Mute channel"),
    ("channel_rack::RackCommand", "Solo", "Solo channel"),
    (
        "channel_rack::RackCommand",
        "Select(-",
        "Select channel above",
    ),
    (
        "channel_rack::RackCommand",
        "Select",
        "Select channel below",
    ),
    ("channel_rack::RackCommand", "Move(-", "Move channel up"),
    ("channel_rack::RackCommand", "Move", "Move channel down"),
    ("channel_rack::RackCommand", "Clone", "Clone channels"),
    ("channel_rack::RackCommand", "Delete", "Delete channels"),
    (
        "channel_rack::RackCommand",
        "Route",
        "Route to free mixer tracks",
    ),
    ("channel_rack::RackCommand", "Copy", "Copy steps"),
    ("channel_rack::RackCommand", "Cut", "Cut steps"),
    ("channel_rack::RackCommand", "Paste", "Paste steps"),
    ("channel_rack::RackCommand", "Shift(-", "Shift steps left"),
    ("channel_rack::RackCommand", "Shift", "Shift steps right"),
    ("mixer::LinkChannels", "", "Link selected channels"),
];

/// Modifier names, in display order. macOS puts Cmd first.
#[cfg(target_os = "macos")]
pub(super) const PLATFORM_KEY: &str = "Cmd";
#[cfg(target_os = "macos")]
pub(super) const ALT_KEY: &str = "Opt";
#[cfg(not(target_os = "macos"))]
pub(super) const PLATFORM_KEY: &str = "Super";
#[cfg(not(target_os = "macos"))]
pub(super) const ALT_KEY: &str = "Alt";
pub(super) const CONTROL_KEY: &str = "Ctrl";
pub(super) const SHIFT_KEY: &str = "Shift";

/// gpui key names and how the sheet writes them.
#[cfg(target_os = "macos")]
pub(super) const KEY_NAMES: [(&str, &str); 14] = [
    ("space", "Space"),
    ("enter", "Return"),
    ("escape", "Esc"),
    ("backspace", "Delete"),
    ("delete", "fn+Delete"),
    ("tab", "Tab"),
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("pageup", "fn+Up"),
    ("pagedown", "fn+Down"),
    ("home", "fn+Left"),
    ("end", "fn+Right"),
];
#[cfg(not(target_os = "macos"))]
pub(super) const KEY_NAMES: [(&str, &str); 14] = [
    ("space", "Space"),
    ("enter", "Enter"),
    ("escape", "Esc"),
    ("backspace", "Backspace"),
    ("delete", "Delete"),
    ("tab", "Tab"),
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("pageup", "PgUp"),
    ("pagedown", "PgDown"),
    ("home", "Home"),
    ("end", "End"),
];
