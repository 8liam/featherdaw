//! Toolbar view.

use gpui::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div,
};
use studio_ui::theme;

use super::config::{KEY_CONTEXT, LABEL};
use super::types::Toolbar;

impl Toolbar {
    /// Creates the view.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for Toolbar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // STUB(D): the real Toolbar.
        let theme = theme(cx);
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .w_full()
            .h(theme.sizes.toolbar_height)
            .bg(theme.colors.panel_header)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
