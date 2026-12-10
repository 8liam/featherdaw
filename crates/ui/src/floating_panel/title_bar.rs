//! The 20 px title bar: menu triangle, header controls, title, window buttons.

use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};

use super::{
    config::*,
    types::{FloatingPanel, FloatingPanelEvent, PanelWindowState},
};
use crate::fl_icon::{FlGlyph, FlIcon};
use crate::theme::theme;

fn button(
    id: &'static str,
    icon: FlIcon,
    cx: &App,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let colors = theme(cx).colors;
    div()
        .id(ElementId::from(id))
        .flex_shrink_0()
        .size(px(BUTTON_SIZE))
        .rounded(px(BUTTON_CORNER))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(colors.hover))
        // The title bar drags the panel; a button press must not start a move.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(click)
        .child(FlGlyph::new(icon).size(px(GLYPH_SIZE)).color(colors.text))
        .into_any_element()
}

impl FloatingPanel {
    pub(super) fn title_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = theme(cx).colors;
        let mut bar = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(TITLE_GAP))
            .h(px(TITLE_HEIGHT))
            .px(px(TITLE_PADDING))
            .bg(colors.title_bar)
            .border_b_1()
            .border_color(colors.border)
            .text_size(px(TITLE_TEXT_SIZE));
        if let Some(menu) = self.on_menu.clone() {
            bar = bar.child(button(MENU_ID, MENU_ICON, cx, move |event, window, cx| {
                menu(event, window, cx)
            }));
        }
        if let Some(header) = self.header.clone() {
            bar = bar.child(
                div()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(header),
            );
        }
        let mut title = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(self.title.clone());
        if self.state != PanelWindowState::Maximized {
            title = title.cursor_move().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.begin(event, false, cx)),
            );
        }
        bar.child(title)
            .child(button(
                MINIMIZE_ID,
                MINIMIZE_ICON,
                cx,
                cx.listener(|this, _, _, cx| this.toggle(PanelWindowState::Minimized, cx)),
            ))
            .child(button(
                MAXIMIZE_ID,
                MAXIMIZE_ICON,
                cx,
                cx.listener(|this, _, _, cx| this.toggle(PanelWindowState::Maximized, cx)),
            ))
            .child(button(
                CLOSE_ID,
                CLOSE_ICON,
                cx,
                cx.listener(|_, _, _, cx| cx.emit(FloatingPanelEvent::CloseRequested)),
            ))
            .into_any_element()
    }
}
