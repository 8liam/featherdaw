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
pub use macos::EditorWindow;

/// Whether this platform can embed plugin views in a native window.
pub const EMBEDDING_SUPPORTED: bool = cfg!(target_os = "macos");
