//! Where the panel of a plugin editor opens. Pure arithmetic, in the pixels
//! of the area the panels float over.

use super::config::PLUGIN_CASCADE;

/// A rectangle, or a size at the origin.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Area {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl Area {
    fn right(self) -> f32 {
        self.x + self.width
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }

    fn at(self, (x, y): (f32, f32)) -> Self {
        Self { x, y, ..self }
    }

    /// Area shared with `other`.
    fn shared(self, other: Self) -> f32 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    fn is_in(self, room: Self) -> bool {
        self.x >= 0.0 && self.y >= 0.0 && self.right() <= room.width && self.bottom() <= room.height
    }

    /// Moved the least way that keeps it in `room`, its top left corner first.
    pub(super) fn kept_in(self, room: Self) -> Self {
        self.at((
            self.x.min(room.width - self.width).max(0.0),
            self.y.min(room.height - self.height).max(0.0),
        ))
    }
}

impl Area {
    /// Grown from `before`: stays in `room` if that was in it, else where the
    /// user has put it.
    pub(super) fn kept_with(self, before: Self, room: Self) -> Self {
        if before.is_in(room) {
            self.kept_in(room)
        } else {
            self
        }
    }
}

/// The first place of a panel of size `panel` in `room`: beside `opener`, the
/// panel it was opened from, or over the least of it. Without an opener, the
/// middle. Each place in `taken` moves it a step down and right.
pub(super) fn first_place(panel: Area, room: Area, opener: Option<Area>, taken: &[Area]) -> Area {
    let far = ((room.width - panel.width), (room.height - panel.height));
    let base = match opener {
        None => panel.at((far.0 / 2.0, far.1 / 2.0)),
        Some(opener) => {
            let beside = [
                (opener.right(), opener.y),
                (opener.x - panel.width, opener.y),
                (opener.x, opener.y - panel.height),
                (opener.x, opener.bottom()),
            ]
            .map(|place| panel.at(place));
            let corners = [(far.0, 0.0), (0.0, 0.0), (far.0, far.1), (0.0, far.1)]
                .map(|place| panel.at(place));
            beside
                .into_iter()
                // Beside it, but slid along its edge to fit.
                .chain(beside.map(|place| place.kept_in(room)))
                .chain(corners)
                .filter(|place| place.is_in(room))
                .min_by(|a, b| a.shared(opener).total_cmp(&b.shared(opener)))
                .unwrap_or_default()
        }
    };
    let base = panel.at((base.x, base.y)).kept_in(room);
    let step_in = |start: f32, room: f32, step: f32| {
        let end = start + step;
        // Past the edge it starts over at the other side.
        if room <= 0.0 { 0.0 } else { end % (room + 1.0) }
    };
    (0..=taken.len())
        .map(|count| {
            let step = count as f32 * PLUGIN_CASCADE;
            panel.at((step_in(base.x, far.0, step), step_in(base.y, far.1, step)))
        })
        .find(|place| {
            !taken.iter().any(|other| {
                (other.x - place.x).abs() < PLUGIN_CASCADE
                    && (other.y - place.y).abs() < PLUGIN_CASCADE
            })
        })
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1200.0,
        height: 800.0,
    };

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn opens_beside_the_panel_it_came_from() {
        let panel = area(0.0, 0.0, 500.0, 400.0);
        let left = area(20.0, 100.0, 500.0, 300.0);
        assert_eq!(first_place(panel, ROOM, Some(left), &[]).x, 520.0);
        let right = area(650.0, 100.0, 500.0, 300.0);
        assert_eq!(first_place(panel, ROOM, Some(right), &[]).x, 150.0);
        // Low down it slides up along the edge rather than leaving the room.
        let low = area(20.0, 600.0, 500.0, 200.0);
        let place = first_place(panel, ROOM, Some(low), &[]);
        assert_eq!(place.shared(low), 0.0);
        assert!(place.is_in(ROOM));
    }

    #[test]
    fn never_covers_all_of_the_opener_when_there_is_room() {
        let opener = area(300.0, 200.0, 600.0, 300.0);
        for size in [(700.0, 500.0), (1000.0, 600.0), (1150.0, 750.0)] {
            let place = first_place(area(0.0, 0.0, size.0, size.1), ROOM, Some(opener), &[]);
            assert!(place.is_in(ROOM), "{size:?}");
            if size.0 < 900.0 {
                assert!(place.shared(opener) < opener.width * opener.height);
            }
        }
    }

    #[test]
    fn each_next_one_is_further_down_and_right() {
        let panel = area(0.0, 0.0, 500.0, 400.0);
        let mut taken = Vec::new();
        for _ in 0..60 {
            let place = first_place(panel, ROOM, None, &taken);
            assert!(place.is_in(ROOM), "{place:?}");
            taken.push(place);
        }
        assert_eq!((taken[0].x, taken[0].y), (350.0, 200.0));
        assert!(taken[1].x > taken[0].x && taken[1].y > taken[0].y);
        assert!(taken[2].x > taken[1].x && taken[2].y > taken[1].y);
    }

    #[test]
    fn a_panel_as_large_as_the_room_starts_at_its_corner() {
        let place = first_place(ROOM, ROOM, Some(area(10.0, 10.0, 300.0, 300.0)), &[ROOM]);
        assert_eq!((place.x, place.y), (0.0, 0.0));
    }
}
