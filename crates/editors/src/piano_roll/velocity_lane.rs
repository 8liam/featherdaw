//! Velocity geometry and editing.

use gpui::{Bounds, Pixels, Point, point, px, size};
use studio_core::Note;

use crate::shared::types::Layout;

pub(crate) const BAR_WIDTH: f32 = 3.0;
pub(crate) const HIT_WIDTH: f32 = 6.0;

pub(crate) fn bounds(layout: Layout) -> Bounds<Pixels> {
    let grid = layout.grid();
    Bounds::new(
        point(grid.origin.x, grid.bottom()),
        size(grid.size.width, layout.velocity),
    )
}

pub(crate) fn bar(bounds: Bounds<Pixels>, x: Pixels, velocity: f32) -> Bounds<Pixels> {
    let height = (bounds.size.height * velocity.clamp(0.0, 1.0)).max(px(1.0));
    Bounds::new(
        point(x, bounds.bottom() - height),
        size(px(BAR_WIDTH), height),
    )
}

pub(crate) fn from_position(layout: Layout, position: Point<Pixels>) -> f32 {
    let lane = bounds(layout);
    let height = f32::from(lane.size.height);
    if height > 0.0 {
        (f32::from(lane.bottom() - position.y) / height).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn change(mut note: Note, value: f32) -> Note {
    note.velocity = value.clamp(0.0, 1.0);
    note
}
