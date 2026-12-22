//! The 20 px title bar: menu triangle, header controls, title, window buttons.

use gpui::{
    AnyElement, AnyView, App, ClickEvent, Context, Div, ElementId, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Role, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Window, div, px,
};

use super::{
    config::*,
    types::{FloatingPanel, FloatingPanelEvent, PanelWindowState},
};
use crate::control::ControlExt as _;
use crate::fl_icon::FlGlyph;
use crate::theme::theme;

fn button(
    (id, icon, label): TitleButton,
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
        .control(Role::Button, cx)
        .aria_label(label)
        .on_click(click)
        .child(FlGlyph::new(icon).size(px(GLYPH_SIZE)).color(colors.text))
        .into_any_element()
}

/// An empty 20 px title bar row in the panel chrome colors. Floating panels
/// fill it with their controls; a docked view such as the playlist uses it
/// for its own title bar.
pub fn title_bar_row(cx: &App) -> Div {
    let colors = theme(cx).colors;
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap(px(TITLE_GAP))
        .h(px(TITLE_HEIGHT))
        .px(px(TITLE_PADDING))
        .bg(colors.title_bar)
        .border_b_1()
        .border_color(colors.border)
        .text_color(colors.text)
        .text_size(px(TITLE_TEXT_SIZE))
}

/// The header controls slot. It takes the free width and gives all of it to
/// the view, so items the view pushes right reach the right edge. The view is
/// cached: it has to notify when what it shows changes, and center itself.
pub fn header_slot(header: AnyView) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        // Clicks on the controls must not start a panel move.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(header.cached(StyleRefinement::default().size_full()))
}

impl FloatingPanel {
    pub(super) fn title_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut bar = title_bar_row(cx);
        if let Some(menu) = self.on_menu.clone() {
            bar = bar.child(button(MENU, cx, move |event, window, cx| {
                menu(event, window, cx)
            }));
        }
        let has_header = self.header.is_some();
        if let Some(header) = self.header.clone() {
            bar = bar.child(header_slot(header));
        }
        let title = div();
        let title = if has_header {
            title.flex_shrink_0().min_w(px(TITLE_DRAG_MIN))
        } else {
            title.flex_1().min_w_0()
        };
        let mut title = title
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
                MINIMIZE,
                cx,
                cx.listener(|this, _, _, cx| this.toggle(PanelWindowState::Minimized, cx)),
            ))
            .child(button(
                MAXIMIZE,
                cx,
                cx.listener(|this, _, _, cx| this.toggle(PanelWindowState::Maximized, cx)),
            ))
            .child(button(
                CLOSE,
                cx,
                cx.listener(|_, _, _, cx| cx.emit(FloatingPanelEvent::CloseRequested)),
            ))
            .into_any_element()
    }
}
