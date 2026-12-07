//! Handlers for global actions.

use gpui::{Context, Window};
use studio_state::actions::TogglePlay;

use super::types::Workspace;

impl Workspace {
    pub(crate) fn toggle_play(
        &mut self,
        _: &TogglePlay,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        // Integration sends this to the engine.
        tracing::info!("toggle play");
    }
}
