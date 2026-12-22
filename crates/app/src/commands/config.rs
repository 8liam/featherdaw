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
pub(super) const KEY_SEPARATOR: &str = ", ";
/// Between the keystrokes of a chord.
pub(super) const CHORD_SEPARATOR: &str = " ";
/// Between a modifier and the key.
pub(super) const MODIFIER_JOIN: &str = "+";
/// Separates the namespace from the action type in an action name.
pub(super) const NAMESPACE_SEPARATOR: &str = "::";

/// In a label key pattern, any single digit.
pub(super) const DIGIT_WILDCARD: &str = "#";
/// Canonical modifier names, as `KeyBinding::new` writes them.
pub(super) const CANONICAL_PRIMARY: &str = "primary";
#[cfg(target_os = "macos")]
pub(super) const CANONICAL_OTHER: &str = "ctrl";
#[cfg(not(target_os = "macos"))]
pub(super) const CANONICAL_OTHER: &str = "super";
pub(super) const CANONICAL_ALT: &str = "alt";
pub(super) const CANONICAL_SHIFT: &str = "shift";
pub(super) const CANONICAL_JOIN: &str = "-";

/// Area of a binding that no menu lists, by action namespace.
pub(super) const AREAS: [(&str, &str); 8] = [
    ("studio", "General"),
    ("featherdaw", "General"),
    ("Playlist", "Playlist"),
    ("PianoRoll", "Piano roll"),
    ("channel_rack", "Channel rack"),
    ("mixer", "Mixer"),
    ("browser", "Browser"),
    ("control", "Controls"),
];

const RAISE: &str = "Raise the value";
const LOWER: &str = "Lower the value";
const RAISE_FINE: &str = "Raise the value in small steps";
const LOWER_FINE: &str = "Lower the value in small steps";

/// Labels for actions whose type name reads badly: action name, canonical
/// key pattern (empty for any key), label.
pub(super) const LABELS: [LabelOverride; 45] = [
    ("studio::OpenSettings", "f10", "MIDI settings"),
    ("studio::OpenSettings", "f11", "Project info"),
    ("studio::ToggleRecord", "", "Arm recording"),
    ("studio::ToggleCountIn", "", "Recording count-in"),
    ("studio::PlayPause", "", "Play or pause"),
    ("studio::CloseFocusedPanel", "", "Close the focused panel"),
    ("studio::CyclePanels", "", "Next panel"),
    ("studio::OpenRecent", "", "Open a recent project"),
    ("channel_rack::FocusPlaylist", "", "Focus the playlist"),
    ("channel_rack::RackCommand", "#", "Mute channel"),
    ("channel_rack::RackCommand", "primary-#", "Solo channel"),
    ("channel_rack::RackCommand", "up", "Select channel above"),
    ("channel_rack::RackCommand", "down", "Select channel below"),
    ("channel_rack::RackCommand", "alt-up", "Move channel up"),
    ("channel_rack::RackCommand", "alt-down", "Move channel down"),
    ("channel_rack::RackCommand", "alt-c", "Clone channels"),
    ("channel_rack::RackCommand", "alt-delete", "Delete channels"),
    (
        "channel_rack::RackCommand",
        "primary-l",
        "Route to free mixer tracks",
    ),
    ("channel_rack::RackCommand", "primary-k", "Graph editor"),
    ("channel_rack::RackCommand", "primary-c", "Copy steps"),
    ("channel_rack::RackCommand", "primary-x", "Cut steps"),
    ("channel_rack::RackCommand", "primary-v", "Paste steps"),
    (
        "channel_rack::RackCommand",
        "primary-shift-left",
        "Shift steps left",
    ),
    (
        "channel_rack::RackCommand",
        "primary-shift-right",
        "Shift steps right",
    ),
    ("channel_rack::RackCommand", "left", "Step before"),
    ("channel_rack::RackCommand", "right", "Step after"),
    (
        "channel_rack::RackCommand",
        "enter",
        "Turn the step on or off",
    ),
    ("channel_rack::RackCommand", "escape", "Leave the steps"),
    (
        "channel_rack::RackCommand",
        "pageup",
        "Previous display filter",
    ),
    (
        "channel_rack::RackCommand",
        "pagedown",
        "Next display filter",
    ),
    ("control::AdjustValue", "up", RAISE),
    ("control::AdjustValue", "right", RAISE),
    ("control::AdjustValue", "down", LOWER),
    ("control::AdjustValue", "left", LOWER),
    ("control::AdjustValue", "shift-up", RAISE_FINE),
    ("control::AdjustValue", "shift-right", RAISE_FINE),
    ("control::AdjustValue", "shift-down", LOWER_FINE),
    ("control::AdjustValue", "shift-left", LOWER_FINE),
    (
        "control::AdjustValue",
        "pageup",
        "Raise the value in large steps",
    ),
    (
        "control::AdjustValue",
        "pagedown",
        "Lower the value in large steps",
    ),
    ("control::AdjustValue", "home", "Set the default value"),
    (
        "control::FocusNextControl",
        "",
        "Next button, knob or fader",
    ),
    (
        "control::FocusPreviousControl",
        "",
        "Previous button, knob or fader",
    ),
    ("control::LeaveControl", "", "Back to the panel"),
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
