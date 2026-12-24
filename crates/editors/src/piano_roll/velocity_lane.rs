//! Event lane geometry: bars for the property the lane targets.

use gpui::{Bounds, Pixels, Point, point, px, size};

use crate::shared::types::Layout;

pub(crate) const BAR_WIDTH: f32 = 3.0;
pub(crate) const HIT_WIDTH: f32 = 6.0;
/// Side of the round head on top of each bar, as FL draws its velocity bars.
pub(crate) const HEAD_SIZE: f32 = 7.0;

pub(crate) fn bounds(layout: Layout) -> Bounds<Pixels> {
    let grid = layout.grid();
    Bounds::new(
        point(grid.origin.x, grid.bottom() + layout.divider),
        size(grid.size.width, layout.velocity),
    )
}

/// A bar `value` (0 to 1) of the lane height tall, standing on the lane bottom.
pub(crate) fn bar(bounds: Bounds<Pixels>, x: Pixels, value: f32) -> Bounds<Pixels> {
    let height = (bounds.size.height * value.clamp(0.0, 1.0)).max(px(1.0));
    Bounds::new(
        point(x, bounds.bottom() - height),
        size(px(BAR_WIDTH), height),
    )
}

/// The round head centred on the top of `bar`.
pub(crate) fn head(bar: Bounds<Pixels>) -> Bounds<Pixels> {
    let side = px(HEAD_SIZE);
    Bounds::new(
        point(bar.center().x - side / 2.0, bar.top() - side / 2.0),
        size(side, side),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_sits_centred_on_the_bar_top() {
        let lane = Bounds::new(point(px(0.0), px(0.0)), size(px(100.0), px(80.0)));
        let bar = bar(lane, px(10.0), 0.5);
        let head = head(bar);
        assert_eq!(head.size, size(px(HEAD_SIZE), px(HEAD_SIZE)));
        assert_eq!(head.center(), point(bar.center().x, bar.top()));
    }
}
