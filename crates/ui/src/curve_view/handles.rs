//! Dragging the points of a curve view.

use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window, point, px,
};

use super::config::{HANDLE_HIT, INSET};
use super::types::HandleHandler;

/// The plot area inside the frame's inset, where `x` and `y` run 0 to 1.
pub(super) fn plot_area(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds {
        origin: bounds.origin + point(px(INSET), px(INSET)),
        size: gpui::size(
            bounds.size.width - px(INSET * 2.0),
            bounds.size.height - px(INSET * 2.0),
        ),
    }
}

/// Where `[x, y]` in 0 to 1, `y` up, sits on screen.
pub(super) fn to_screen(bounds: Bounds<Pixels>, [x, y]: [f32; 2]) -> Point<Pixels> {
    let inner = plot_area(bounds);
    point(
        inner.origin.x + inner.size.width * x.clamp(0.0, 1.0),
        inner.origin.y + inner.size.height * (1.0 - y.clamp(0.0, 1.0)),
    )
}

/// The `[x, y]` in 0 to 1 under `position`, held inside the plot.
pub(super) fn to_unit(bounds: Bounds<Pixels>, position: Point<Pixels>) -> [f32; 2] {
    let inner = plot_area(bounds);
    let share = |offset: Pixels, length: Pixels| {
        let length = f32::from(length);
        if length > 0.0 {
            (f32::from(offset) / length).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    [
        share(position.x - inner.origin.x, inner.size.width),
        1.0 - share(position.y - inner.origin.y, inner.size.height),
    ]
}

/// The handle nearest `position`, if one is close enough to grab.
pub(super) fn grabbed(
    bounds: Bounds<Pixels>,
    handles: &[[f32; 2]],
    position: Point<Pixels>,
) -> Option<usize> {
    handles
        .iter()
        .enumerate()
        .map(|(index, at)| {
            let centre = to_screen(bounds, *at);
            let (dx, dy) = (
                f32::from(centre.x - position.x),
                f32::from(centre.y - position.y),
            );
            (index, dx.hypot(dy))
        })
        .filter(|(_, distance)| *distance <= HANDLE_HIT)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// The handle under drag, kept between renders.
#[derive(Default)]
pub(super) struct HandleGesture {
    active: Option<HandleDrag>,
    /// Where the plot was last painted, for hit tests on mouse down.
    pub(super) bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

#[derive(Clone, Copy)]
struct HandleDrag {
    index: usize,
    at: [f32; 2],
    moved: bool,
}

impl HandleGesture {
    pub(super) fn state(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(id, cx, |_, _| Self::default())
    }

    /// `handles` with the one under drag at the pointer.
    pub(super) fn shown(&self, mut handles: Vec<[f32; 2]>) -> (Vec<[f32; 2]>, Option<usize>) {
        let active = self.active.map(|drag| {
            if let Some(handle) = handles.get_mut(drag.index) {
                *handle = drag.at;
            }
            drag.index
        });
        (handles, active)
    }

    /// Starts a drag if `position` is on a handle. Returns whether it did.
    pub(super) fn press(&mut self, handles: &[[f32; 2]], position: Point<Pixels>) -> bool {
        let Some(bounds) = self.bounds.get() else {
            return false;
        };
        let Some(index) = grabbed(bounds, handles, position) else {
            return false;
        };
        self.active = Some(HandleDrag {
            index,
            at: handles[index],
            moved: false,
        });
        true
    }
}

/// Follows the pointer while a handle is held, and ends the drag on release.
pub(super) fn watch_drag(
    state: &Entity<HandleGesture>,
    bounds: Bounds<Pixels>,
    drag: Option<HandleHandler>,
    release: Option<HandleHandler>,
    window: &mut Window,
) {
    let move_state = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture || event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let at = to_unit(bounds, event.position);
        let moved = move_state.update(cx, |state, _| {
            let held = state.active.as_mut()?;
            if held.at == at {
                return None;
            }
            held.at = at;
            held.moved = true;
            Some(held.index)
        });
        if let Some(index) = moved {
            if let Some(drag) = &drag {
                drag(index, at, window, cx);
            }
            window.refresh();
        }
    });
    let up_state = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
            return;
        }
        let Some(held) = up_state.update(cx, |state, _| state.active.take()) else {
            return;
        };
        if held.moved
            && let Some(release) = &release
        {
            release(held.index, held.at, window, cx);
        }
        window.refresh();
    });
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::*;

    fn frame() -> Bounds<Pixels> {
        Bounds::new(
            point(px(10.0), px(20.0)),
            size(px(100.0 + 2.0 * INSET), px(50.0 + 2.0 * INSET)),
        )
    }

    #[test]
    fn screen_and_unit_positions_round_trip() {
        let bounds = frame();
        for at in [[0.0, 0.0], [0.25, 0.75], [1.0, 1.0]] {
            let back = to_unit(bounds, to_screen(bounds, at));
            assert!((back[0] - at[0]).abs() < 1.0e-5 && (back[1] - at[1]).abs() < 1.0e-5);
        }
        // Outside the plot holds at its edges, `y` up.
        assert_eq!(to_unit(bounds, point(px(0.0), px(0.0))), [0.0, 1.0]);
        assert_eq!(to_unit(bounds, point(px(500.0), px(500.0))), [1.0, 0.0]);
    }

    #[test]
    fn the_nearest_handle_in_reach_is_grabbed() {
        let bounds = frame();
        let handles = [[0.1, 0.5], [0.2, 0.5], [0.9, 0.9]];
        let near_second = to_screen(bounds, [0.17, 0.5]);
        assert_eq!(grabbed(bounds, &handles, near_second), Some(1));
        let empty = to_screen(bounds, [0.5, 0.1]);
        assert_eq!(grabbed(bounds, &handles, empty), None);
    }
}
