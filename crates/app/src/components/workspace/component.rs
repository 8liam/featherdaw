//! Workspace view.

use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div,
};
use studio_editors::Playlist;
use studio_panels::{Browser, HintBar, Toolbar};
use studio_ui::theme;

use super::config::KEY_CONTEXT;
use super::types::Workspace;

impl Workspace {
    /// Builds the child views and focuses the root so keys work at once.
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            focus_handle,
            toolbar: cx.new(|cx| Toolbar::new(window, cx)),
            browser: cx.new(|cx| Browser::new(window, cx)),
            playlist: cx.new(|cx| Playlist::new(window, cx)),
            hint_bar: cx.new(|cx| HintBar::new(window, cx)),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::toggle_play))
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .text_color(colors.text)
            .child(self.toolbar.clone())
            .child(self.main_area())
            .child(self.hint_bar.clone())
    }
}
