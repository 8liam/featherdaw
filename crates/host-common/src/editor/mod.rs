//! The native window a plugin editor is embedded in.
//!
//! On macOS each editor gets its own `NSWindow`; the plugin's view is added
//! to the window's content view. It floats above the app's main window, goes
//! away with it, and stays below other apps while they are in front. Other
//! platforms have no embedding window yet, so hosts fall back to CLAP
//! floating windows or the generic editor there.

use serde::{Deserialize, Serialize};

/// The app's main window, for editor windows of a helper process, which
/// AppKit cannot tie to it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MainWindow {
    /// The system's number of the window, 0 when there is none.
    pub number: i64,
    /// Minimized, or hidden with the app.
    pub hidden: bool,
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::{EditorWindow, become_accessory_app, follow_main_window, main_window, pump_events};

/// Lets a process without an app run loop show windows. Only macOS needs it.
#[cfg(not(target_os = "macos"))]
pub fn become_accessory_app() {}

/// Handles window and run loop events of the main thread for up to `wait` in
/// a process without an app run loop. Only macOS has any here; other
/// platforms sleep.
#[cfg(not(target_os = "macos"))]
pub fn pump_events(wait: std::time::Duration) {
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
}

/// The main window of this process. Only macOS needs it.
#[cfg(not(target_os = "macos"))]
pub fn main_window() -> MainWindow {
    MainWindow::default()
}

/// Tells a helper process about the app's main window. Only macOS needs it.
#[cfg(not(target_os = "macos"))]
pub fn follow_main_window(_: MainWindow) {}

/// Whether this platform can embed plugin views in a native window.
pub const EMBEDDING_SUPPORTED: bool = cfg!(target_os = "macos");
