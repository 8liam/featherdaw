//! Collects bindings from every UI crate.

use gpui::KeyBinding;
use studio_state::actions::TogglePlay;

use super::config::{QUIT, TOGGLE_PLAY, WORKSPACE_NOT_INPUT};

gpui::actions!(openstudio, [Quit]);

/// Every binding of the app.
pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    let app = vec![
        KeyBinding::new(TOGGLE_PLAY, TogglePlay, Some(WORKSPACE_NOT_INPUT)),
        KeyBinding::new(QUIT, Quit, None),
    ];
    [
        studio_ui::key_bindings(),
        studio_editors::key_bindings(),
        studio_panels::key_bindings(),
        app,
    ]
    .concat()
}
