//! Floating panel interactions and frame.

use std::rc::Rc;

use gpui::{
    AnyView, App, ClickEvent, Context, DispatchPhase, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Render, SharedString, Styled as _, Window, canvas, div, px,
};
use studio_core::PanelGeometry;

use super::{
    config::*,
    paint::grip,
    types::{FloatingPanel, FloatingPanelEvent, Gesture, PanelWindowState},
};
use crate::theme::theme;

impl EventEmitter<FloatingPanelEvent> for FloatingPanel {}

impl FloatingPanel {
    /// Wraps `content` at the given geometry.
    pub fn new(
        title: SharedString,
        content: AnyView,
        geometry: PanelGeometry,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            tab_order: 0,
            title,
            content,
            geometry,
            header: None,
            on_menu: None,
            state: PanelWindowState::Normal,
            gesture: None,
        }
    }

    /// Replaces the title text.
    pub fn set_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        if self.title != title {
            self.title = title;
            cx.notify();
        }
    }

    /// Puts a view between the title and the window buttons, such as a panel's tool buttons.
    pub fn set_header_controls(&mut self, header: Option<AnyView>, cx: &mut Context<Self>) {
        self.header = header;
        cx.notify();
    }

    /// Shows the menu triangle at the left of the title bar and calls `handler` on click.
    pub fn set_menu_handler(
        &mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.on_menu = Some(Rc::new(handler));
        cx.notify();
    }

    /// Places the panel's controls among those of the other panels.
    pub fn set_tab_order(&mut self, order: isize, cx: &mut Context<Self>) {
        self.tab_order = order;
        cx.notify();
    }

    /// Normal, minimized or maximized.
    pub fn window_state(&self) -> PanelWindowState {
        self.state
    }

    /// Enters `state`, or returns to normal when already in it.
    pub(super) fn toggle(&mut self, state: PanelWindowState, cx: &mut Context<Self>) {
        self.state = if self.state == state {
            PanelWindowState::Normal
        } else {
            state
        };
        self.gesture = None;
        cx.emit(FloatingPanelEvent::StateChanged(self.state));
        cx.notify();
    }

    /// Shows a minimized panel at its place again.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        if self.state == PanelWindowState::Minimized {
            self.toggle(PanelWindowState::Minimized, cx);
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

    pub(super) fn begin(&mut self, event: &MouseDownEvent, resize: bool, cx: &mut Context<Self>) {
        let allowed = match self.state {
            PanelWindowState::Normal => true,
            PanelWindowState::Minimized => !resize,
            PanelWindowState::Maximized => false,
        };
        if !allowed {
            return;
        }
        self.gesture = Some(Gesture {
            at: event.position,
            geometry: self.geometry,
            resize,
        });
        cx.stop_propagation();
        cx.notify();
    }
}

impl Focusable for FloatingPanel {
    /// Holds the focus of the title bar and the content.
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for FloatingPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let move_entity = cx.entity().downgrade();
        let up_entity = move_entity.clone();
        let title = self.title_bar(cx);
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
        let mut frame = div().absolute();
        frame = match self.state {
            PanelWindowState::Maximized => frame.inset_0(),
            PanelWindowState::Normal | PanelWindowState::Minimized => frame
                .left(px(self.geometry.x))
                .top(px(self.geometry.y))
                .w(px(self.geometry.width.max(MIN_WIDTH))),
        };
        frame = match self.state {
            PanelWindowState::Normal => frame.h(px(self.geometry.height.max(MIN_HEIGHT))),
            PanelWindowState::Minimized | PanelWindowState::Maximized => frame,
        };
        let frame = frame
            .flex()
            .flex_col()
            .overflow_hidden()
            .occlude()
            .track_focus(&self.focus_handle)
            .tab_group()
            .tab_index(self.tab_order)
            // The workspace moves the focus into the content.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .capture_any_mouse_down(cx.listener(|_, _, _, cx| cx.emit(FloatingPanelEvent::Focused)))
            .border_1()
            .border_color(colors.border)
            .rounded(px(CORNER))
            // Lifts the panel off the playlist behind it.
            .shadow_lg()
            .bg(colors.panel)
            .text_color(colors.text)
            .child(title);
        if self.state == PanelWindowState::Minimized {
            return frame.child(capture);
        }
        let frame = frame.child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(self.content.clone()),
        );
        if self.state == PanelWindowState::Normal {
            frame.child(resize).child(capture)
        } else {
            frame.child(capture)
        }
    }
}
