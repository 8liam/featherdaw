//! Curve view rendering.

use gpui::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, RenderOnce, Styled as _, Window, canvas, div, prelude::FluentBuilder as _,
    px,
};

use super::{
    config::*,
    handles::{HandleGesture, watch_drag},
    paint::{Picture, paint},
    types::{CurveHandles, CurveView},
};
use crate::theme::theme;

impl RenderOnce for CurveView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors.unwrap_or(theme(cx).colors).for_pictures();
        let (points, backdrop, grid) = (self.points, self.backdrop, self.grid);
        let (stroke, marker) = (self.stroke, self.marker);
        let playhead = self.playhead;
        let bipolar = self.bipolar;
        let height = self.height.unwrap_or(px(DEFAULT_HEIGHT));
        let mut grab = None;
        let painted = self.handles.map(|handles| {
            let CurveHandles {
                id,
                points,
                on_drag,
                on_release,
            } = handles;
            let state = HandleGesture::state(id.clone(), window, cx);
            let (shown, active) = state.read(cx).shown(points.clone());
            grab = Some((id, state.clone(), points));
            (state, shown, active, on_drag, on_release)
        });
        let frame = div()
            .map(|frame| {
                if self.fill {
                    frame.h_full().min_h(height)
                } else {
                    frame.h(height)
                }
            })
            .rounded(px(CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        let (shown, active) = painted
                            .as_ref()
                            .map_or((&[][..], None), |(_, shown, active, ..)| {
                                (shown.as_slice(), *active)
                            });
                        let picture = Picture {
                            points: &points,
                            backdrop: &backdrop,
                            grid: &grid,
                            stroke,
                            marker,
                            playhead,
                            bipolar,
                            handles: shown,
                            active,
                        };
                        paint(bounds, picture, colors, window);
                        if let Some((state, _, _, drag, release)) = &painted {
                            state.read(cx).bounds.set(Some(bounds));
                            watch_drag(state, bounds, drag.clone(), release.clone(), window);
                        }
                    },
                )
                .size_full(),
            );
        let frame = match self.width {
            Some(width) => frame.w(width),
            None => frame.w_full(),
        };
        draggable(frame, grab)
    }
}

/// `frame` with presses on its points starting a drag.
fn draggable(
    frame: Div,
    grab: Option<(ElementId, Entity<HandleGesture>, Vec<[f32; 2]>)>,
) -> AnyElement {
    let Some((id, state, points)) = grab else {
        return frame.into_any_element();
    };
    frame
        .id(id)
        .cursor_crosshair()
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let pressed = state.update(cx, |state, _| state.press(&points, event.position));
            if pressed {
                cx.stop_propagation();
                window.refresh();
            }
        })
        .into_any_element()
}
