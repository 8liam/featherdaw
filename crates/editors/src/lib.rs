//! The playlist and the piano roll.

pub mod automation;
pub mod piano_roll;
pub mod playlist;
mod shared;

use gpui::KeyBinding;

pub use automation::AutomationEditor;
pub use piano_roll::PianoRoll;
pub use playlist::Playlist;

/// Bindings of every editor.
pub fn key_bindings() -> Vec<KeyBinding> {
    [playlist::key_bindings(), piano_roll::key_bindings()].concat()
}
