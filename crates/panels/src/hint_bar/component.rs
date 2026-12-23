//! Hint bar view.

use gpui::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div, px,
};
use studio_state::AppState;
use studio_ui::theme;

use super::config::{CORNER, KEY_CONTEXT, LINE_HEIGHT, MAX_LINES, PADDING, TEXT_SIZE};
use super::types::HintBar;

impl HintBar {
    /// Creates the view.
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = AppState::global(cx).workspace.clone();
        cx.observe(&workspace, |this, workspace, cx| {
            let hint = &workspace.read(cx).hint;
            if this.hint != *hint {
                this.hint = hint.clone();
                cx.notify();
            }
        })
        .detach();
        Self {
            focus_handle: cx.focus_handle(),
            hint: workspace.read(cx).hint.clone(),
        }
    }
}

impl Focusable for HintBar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for HintBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme(cx);
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .size_full()
            .min_h(theme.sizes.hint_bar_height)
            .flex()
            .items_center()
            .rounded(px(CORNER))
            .bg(theme.colors.panel)
            .text_color(theme.colors.text_muted)
            .text_size(px(TEXT_SIZE))
            .line_height(px(LINE_HEIGHT))
            .px(px(PADDING))
            .child(
                div()
                    .w_full()
                    .line_clamp(MAX_LINES)
                    .child(self.hint.clone()),
            )
    }
}
