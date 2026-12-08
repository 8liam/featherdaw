//! Floating panel interactions and frame.

use gpui::{
    AnyView, Context, DispatchPhase, EventEmitter, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use studio_core::PanelGeometry;

use super::{
    config::*,
    paint::grip,
    types::{FloatingPanel, FloatingPanelEvent, Gesture},
};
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
            gesture: None,
        }
    }

    /// Current panel geometry.
    pub fn geometry(&self) -> PanelGeometry {
        self.geometry
    }

    /// Restores geometry supplied by the workspace.
    pub fn set_geometry(&mut self, geometry: PanelGeometry, cx: &mut Context<Self>) {
        if self.geometry != geometry && self.gesture.is_none() {
            self.geometry = geometry;
            cx.notify();
        }
    }

    fn begin(&mut self, event: &MouseDownEvent, resize: bool, cx: &mut Context<Self>) {
        self.gesture = Some(Gesture {
            at: event.position,
            geometry: self.geometry,
            resize,
        });
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for FloatingPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let move_entity = cx.entity().downgrade();
        let up_entity = move_entity.clone();
        let title = div()
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .h(px(TITLE_HEIGHT))
            .px(px(TITLE_PADDING))
            .bg(colors.panel_header)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_move()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event, _, cx| this.begin(event, false, cx)),
                    )
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id("close")
                    .size(px(CLOSE_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|style| style.text_color(colors.accent))
                    .on_click(
                        cx.listener(|_, _, _, cx| cx.emit(FloatingPanelEvent::CloseRequested)),
                    )
                    .child(CLOSE),
            );
        let resize = div()
            .absolute()
            .right_0()
            .bottom_0()
            .size(px(RESIZE_SIZE))
            .cursor_nwse_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.begin(event, true, cx)),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| grip(bounds, colors.text_muted, window),
                )
                .size_full(),
            );
        let capture = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture
                        || event.pressed_button != Some(MouseButton::Left)
                    {
                        return;
                    }
                    let _ = move_entity.update(cx, |panel, cx| {
                        let Some(gesture) = panel.gesture else { return };
                        let delta = event.position - gesture.at;
                        let mut geometry = gesture.geometry;
                        if gesture.resize {
                            geometry.width = (geometry.width + f32::from(delta.x)).max(MIN_WIDTH);
                            geometry.height =
                                (geometry.height + f32::from(delta.y)).max(MIN_HEIGHT);
                        } else {
                            geometry.x = (geometry.x + f32::from(delta.x)).max(0.0);
                            geometry.y = (geometry.y + f32::from(delta.y)).max(0.0);
                        }
                        if geometry != panel.geometry {
                            panel.geometry = geometry;
                            cx.notify();
                        }
                    });
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let _ = up_entity.update(cx, |panel, cx| {
                        if let Some(gesture) = panel.gesture.take() {
                            if panel.geometry != gesture.geometry {
                                cx.emit(if gesture.resize {
                                    FloatingPanelEvent::Resized(panel.geometry)
                                } else {
                                    FloatingPanelEvent::Moved(panel.geometry)
                                });
                            }
                            cx.notify();
                        }
                    });
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .absolute()
            .left(px(self.geometry.x))
            .top(px(self.geometry.y))
            .w(px(self.geometry.width.max(MIN_WIDTH)))
            .h(px(self.geometry.height.max(MIN_HEIGHT)))
            .flex()
            .flex_col()
            .overflow_hidden()
            .occlude()
            .capture_any_mouse_down(cx.listener(|_, _, _, cx| cx.emit(FloatingPanelEvent::Focused)))
            .border_1()
            .border_color(colors.border)
            .rounded(px(CORNER))
            // Lifts the panel off the playlist behind it.
            .shadow_lg()
            .bg(colors.panel)
            .text_color(colors.text)
            .child(title)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.content.clone()),
            )
            .child(resize)
            .child(capture)
    }
}
