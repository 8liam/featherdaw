//! Where the parts of an editor sit. Painting and hit testing both read it.

use gpui::{Bounds, Pixels, point, px, size};

use super::Kind;
use crate::shared::config::*;

/// The parts of an editor's canvas.
#[derive(Clone, Copy, Default)]
pub(crate) struct Layout {
    /// The canvas without the margins around the piano roll.
    pub(crate) bounds: Bounds<Pixels>,
    /// Width of the track headers or the keyboard.
    pub(crate) header: Pixels,
    pub(crate) ruler: Pixels,
    /// Lane of the marker names with the gap under it. Zero in the piano roll.
    pub(crate) markers: Pixels,
    /// Divider above the event lane. Zero without one.
    pub(crate) divider: Pixels,
    /// Event lane.
    pub(crate) velocity: Pixels,
}

impl Layout {
    /// The layout of a `kind` editor on `canvas`, with `header` pixels left of
    /// the grid, a ruler of `ruler` pixels and an event lane of `lane` pixels
    /// where there is room for it.
    pub(crate) fn new(
        kind: Kind,
        canvas: Bounds<Pixels>,
        header: Pixels,
        ruler: Pixels,
        lane: Option<f32>,
    ) -> Self {
        match kind {
            Kind::Playlist => Self {
                bounds: canvas,
                header,
                ruler,
                markers: px(MARKER_LANE_HEIGHT + MARKER_LANE_GAP),
                ..Self::default()
            },
            Kind::PianoRoll => {
                let margin = size(
                    px(PIANO_MARGIN_LEFT + PIANO_MARGIN_RIGHT),
                    px(PIANO_MARGIN_BOTTOM),
                );
                let bounds = Bounds::new(
                    canvas.origin + point(px(PIANO_MARGIN_LEFT), px(0.0)),
                    size(
                        (canvas.size.width - margin.width).max(px(0.0)),
                        (canvas.size.height - margin.height).max(px(0.0)),
                    ),
                );
                let layout = Self {
                    bounds,
                    header,
                    ruler,
                    ..Self::default()
                };
                let velocity = lane.map_or(px(0.0), |lane| px(lane).min(layout.lane_limit()));
                Self {
                    divider: if velocity > px(0.0) {
                        px(LANE_DIVIDER_HEIGHT)
                    } else {
                        px(0.0)
                    },
                    velocity,
                    ..layout
                }
            }
        }
    }

    /// Tallest event lane that leaves the notes their share.
    pub(crate) fn lane_limit(self) -> Pixels {
        ((self.bounds.size.height - self.ruler).max(px(0.0)) * VELOCITY_LANE_SHARE).floor()
    }

    pub(crate) fn grid(self) -> Bounds<Pixels> {
        let top = self.ruler + self.markers;
        Bounds::new(
            self.bounds.origin + point(self.header, top),
            size(
                (self.bounds.size.width - self.header).max(px(0.0)),
                (self.bounds.size.height - top - self.divider - self.velocity).max(px(0.0)),
            ),
        )
    }

    pub(crate) fn width(self) -> f32 {
        f32::from(self.grid().size.width)
    }

    /// The ruler over the grid.
    pub(crate) fn ruler_bounds(self) -> Bounds<Pixels> {
        let grid = self.grid();
        Bounds::new(
            point(grid.left(), self.bounds.top()),
            size(grid.size.width, self.ruler),
        )
    }

    /// The lane of the marker names, without the gap under it.
    pub(crate) fn marker_lane(self) -> Bounds<Pixels> {
        let ruler = self.ruler_bounds();
        Bounds::new(
            ruler.bottom_left(),
            size(
                ruler.size.width,
                (self.markers - px(MARKER_LANE_GAP)).max(px(0.0)),
            ),
        )
    }

    /// The chip of the playlist track that takes `height` from `top` on.
    pub(crate) fn track_chip(self, top: Pixels, height: Pixels) -> Bounds<Pixels> {
        Bounds::new(
            point(self.bounds.left(), top),
            size(
                (self.header - px(TRACK_CHIP_GUTTER)).max(px(0.0)),
                (height - px(TRACK_GAP)).max(px(0.0)),
            ),
        )
    }

    /// The divider that sets the height of the event lane.
    pub(crate) fn lane_divider(self) -> Option<Bounds<Pixels>> {
        (self.divider > px(0.0)).then(|| {
            Bounds::new(
                point(self.bounds.left(), self.grid().bottom()),
                size(self.bounds.size.width, self.divider),
            )
        })
    }

    /// The track of the piano roll's scrollbar, in the right margin.
    pub(crate) fn scrollbar(self) -> Bounds<Pixels> {
        let grid = self.grid();
        Bounds::new(
            point(grid.right() + px(SCROLLBAR_GAP), grid.top()),
            size(px(SCROLLBAR_WIDTH), grid.size.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACKS: Pixels = px(114.0);
    const KEYS: Pixels = px(74.0);
    const RULER: Pixels = px(22.0);

    fn canvas(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(20.0)), size(px(width), px(height)))
    }

    #[test]
    fn the_marker_lane_sits_between_the_ruler_and_the_tracks() {
        let layout = Layout::new(Kind::Playlist, canvas(800.0, 600.0), TRACKS, RULER, None);
        let (ruler, lane, grid) = (layout.ruler_bounds(), layout.marker_lane(), layout.grid());
        assert_eq!(lane.top(), ruler.bottom());
        assert_eq!(lane.size.height, px(MARKER_LANE_HEIGHT));
        assert_eq!(grid.top(), lane.bottom() + px(MARKER_LANE_GAP));
        assert_eq!((lane.left(), lane.right()), (grid.left(), grid.right()));
        assert!(layout.lane_divider().is_none());
    }

    #[test]
    fn track_chips_leave_a_gap_to_the_grid_and_the_next_track() {
        let layout = Layout::new(Kind::Playlist, canvas(800.0, 600.0), TRACKS, RULER, None);
        let chip = layout.track_chip(px(100.0), px(54.0));
        assert_eq!(chip.size, size(px(102.0), px(51.0)));
        assert_eq!(chip.right() + px(TRACK_CHIP_GUTTER), layout.grid().left());
    }

    #[test]
    fn the_event_lane_takes_its_height_up_to_a_third_of_the_body() {
        let tall = Layout::new(
            Kind::PianoRoll,
            canvas(817.0, 684.0),
            KEYS,
            RULER,
            Some(VELOCITY_LANE_HEIGHT),
        );
        assert_eq!(tall.velocity, px(VELOCITY_LANE_HEIGHT));
        let low = Layout::new(
            Kind::PianoRoll,
            canvas(817.0, 327.0),
            KEYS,
            RULER,
            Some(VELOCITY_LANE_HEIGHT),
        );
        assert_eq!(low.velocity, px(100.0));
        let divider = low.lane_divider().unwrap();
        assert_eq!(divider.top(), low.grid().bottom());
        assert_eq!(divider.bottom() + low.velocity, low.bounds.bottom());
        let hidden = Layout::new(Kind::PianoRoll, canvas(817.0, 327.0), KEYS, RULER, None);
        assert!(hidden.lane_divider().is_none());
        assert_eq!(hidden.grid().bottom(), hidden.bounds.bottom());
    }
}
