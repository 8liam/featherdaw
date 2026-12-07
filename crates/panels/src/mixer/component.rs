//! Mixer view.

use gpui::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div,
};
use studio_ui::theme;

use super::config::{KEY_CONTEXT, LABEL};
use super::types::Mixer;

impl Mixer {
    /// Creates the view.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for Mixer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Mixer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // STUB(D): the real Mixer.
        let theme = theme(cx);
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(theme.colors.panel)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
