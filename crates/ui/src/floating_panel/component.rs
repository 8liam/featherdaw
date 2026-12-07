//! Floating panel behavior and rendering.

use gpui::{
    AnyView, Context, EventEmitter, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use studio_core::PanelGeometry;

use super::types::{FloatingPanel, FloatingPanelEvent};
use crate::theme::theme;

impl EventEmitter<FloatingPanelEvent> for FloatingPanel {}

impl FloatingPanel {
    /// Wraps `content` at the given geometry.
    pub fn new(
        title: SharedString,
        content: AnyView,
        geometry: PanelGeometry,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            title,
            content,
            geometry,
        }
    }
}

impl Render for FloatingPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // STUB(B): title bar drag, close button, resize handle and focus.
        let theme = theme(cx);
        div()
            .absolute()
            .left(px(self.geometry.x))
            .top(px(self.geometry.y))
            .w(px(self.geometry.width))
            .h(px(self.geometry.height))
            .bg(theme.colors.panel)
            .text_color(theme.colors.text)
            .child(self.title.clone())
            .child(self.content.clone())
    }
}
