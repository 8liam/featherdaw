//! Widget key bindings.

mod config;

use gpui::KeyBinding;

pub use config::{BROWSER_KEY, BROWSER_KEY_LABEL};

/// Bindings of the widgets.
pub fn key_bindings() -> Vec<KeyBinding> {
    crate::control::key_bindings()
}

/// Builds a static GPUI shortcut with Cmd on macOS and Ctrl elsewhere.
/// `KeyBinding::new` requires explicit modifiers. GPUI only resolves its
/// `secondary-` alias when loading a binding with a platform context.
#[macro_export]
macro_rules! primary_shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Formats a shortcut written with macOS key names for the current platform.
pub fn shortcut_label(label: &'static str) -> gpui::SharedString {
    if cfg!(target_os = "macos") {
        label.into()
    } else {
        label
            .replace("Cmd+", "Ctrl+")
            .replace("Opt+", "Alt+")
            .replace("Return", "Enter")
            .into()
    }
}
