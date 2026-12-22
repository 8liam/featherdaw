//! The native window a plugin editor is embedded in.
//!
//! On macOS each editor gets its own floating `NSWindow`; the plugin's view
//! is added to the window's content view. Other platforms have no embedding
//! window yet, so hosts fall back to CLAP floating windows or the generic
//! editor there.

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::{EditorWindow, become_accessory_app, pump_events};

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

/// Whether this platform can embed plugin views in a native window.
pub const EMBEDDING_SUPPORTED: bool = cfg!(target_os = "macos");
