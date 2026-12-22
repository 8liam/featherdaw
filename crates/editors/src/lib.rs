//! The playlist, the piano roll, the audio editor and the pitch editor.

pub mod audio_editor;
pub mod automation;
pub mod piano_roll;
pub mod pitch_editor;
pub mod playlist;
mod shared;

use gpui::KeyBinding;

pub use audio_editor::AudioEditor;
pub use automation::AutomationEditor;
pub use piano_roll::PianoRoll;
pub use pitch_editor::PitchEditor;
pub use playlist::Playlist;
pub use shared::{config::TOOLBAR_PLACEMENT, types::ToolbarPlacement};

/// Bindings of every editor.
pub fn key_bindings() -> Vec<KeyBinding> {
    [
        playlist::key_bindings(),
        playlist::clip_properties::key_bindings(),
        piano_roll::key_bindings(),
        audio_editor::key_bindings(),
        pitch_editor::key_bindings(),
    ]
    .concat()
}
