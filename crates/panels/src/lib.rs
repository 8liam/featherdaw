//! Toolbar, hint bar, browser, channel rack, mixer, launch grid and parameter
//! editor.

mod automation_menu;
pub mod browser;
pub mod channel_rack;
mod controllers;
pub mod hint_bar;
pub mod link_dialog;
pub mod mixer;
pub mod param_editor;
pub mod performance;
mod plugin_menu;
pub mod plugin_picker;
mod plugin_sandbox;
pub mod presets;
pub mod toolbar;

use gpui::KeyBinding;

pub use browser::Browser;
pub use channel_rack::{ChannelRack, ChannelRackHeader};
pub use hint_bar::HintBar;
pub use mixer::{Mixer, MixerHeader};
pub use param_editor::{EditorPane, EditorPaneEvent, EditorPanel, ParamEditor};
pub use performance::{Performance, PerformanceHeader};
pub use toolbar::Toolbar;

/// Bindings of every panel.
pub fn key_bindings() -> Vec<KeyBinding> {
    [
        browser::key_bindings(),
        channel_rack::key_bindings(),
        mixer::key_bindings(),
        toolbar::key_bindings(),
    ]
    .concat()
}
