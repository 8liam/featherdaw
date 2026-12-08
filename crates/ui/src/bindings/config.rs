//! Browser shortcut shared by the workspace binding, menu and help.

/// Linux desktops can reserve Alt+F8 for resizing the active window.
#[cfg(target_os = "linux")]
pub const BROWSER_KEY: &str = "f8";
#[cfg(not(target_os = "linux"))]
pub const BROWSER_KEY: &str = "alt-f8";

#[cfg(target_os = "linux")]
pub const BROWSER_KEY_LABEL: &str = "F8";
#[cfg(target_os = "macos")]
pub const BROWSER_KEY_LABEL: &str = "Opt+F8";
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub const BROWSER_KEY_LABEL: &str = "Alt+F8";
