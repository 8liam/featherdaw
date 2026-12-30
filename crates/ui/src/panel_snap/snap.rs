//! The arithmetic of a panel drag.

use super::config::*;
use super::types::*;

/// One axis of a rectangle.
#[derive(Clone, Copy)]
struct Span {
    from: f32,
    to: f32,
}

impl Span {
    /// Whether the spans overlap or come close.
    fn near(self, other: Self) -> bool {
        self.from <= other.to + SNAP_DISTANCE && other.from <= self.to + SNAP_DISTANCE
    }

    fn around(self, other: Self) -> Self {
        Self {
            from: self.from.min(other.from),
            to: self.to.max(other.to),
        }
    }
}

/// Lowest and highest allowed position. The low one wins when they cross, in
/// a room smaller than the panel.
#[derive(Clone, Copy)]
struct Limits {
    low: f32,
    high: f32,
}

impl Limits {
    fn hold(self, value: f32) -> f32 {
        value.min(self.high).max(self.low)
    }

    fn allow(self, value: f32) -> bool {
        self.hold(value) == value
    }
}

/// An edge that sticks: how far it moves, where it ends up, and the panel it
/// sticks to on the other axis. `None` is the room.
#[derive(Clone, Copy)]
struct Stick {
    shift: f32,
    at: f32,
    to: Option<Span>,
}

fn across(rect: PanelRect) -> Span {
    Span {
        from: rect.x,
        to: rect.right(),
    }
}

fn down(rect: PanelRect) -> Span {
    Span {
        from: rect.y,
        to: rect.bottom(),
    }
}

/// Where the left edge of a panel may be.
fn reach_across(width: f32, grab: GrabArea, room: Room) -> Limits {
    let area = match grab.from_left {
        Some(left) => left,
        // Only the end of the title bar drags, so the right side of the panel
        // may leave the room no further than that.
        None => width - grab.from_right - REACH,
    };
    Limits {
        low: REACH + grab.from_right - width,
        high: room.width - REACH - area,
    }
}

/// Where the top edge of a panel may be.
fn reach_down(grab: GrabArea, room: Room) -> Limits {
    Limits {
        low: 0.0,
        high: room.height - grab.height,
    }
}

/// Moves a panel back so far that its title bar can be grabbed.
pub fn keep_in_reach(rect: PanelRect, grab: GrabArea, room: Room) -> PanelRect {
    PanelRect {
        x: reach_across(rect.width, grab, room).hold(rect.x),
        y: reach_down(grab, room).hold(rect.y),
        ..rect
    }
}

/// A panel that filled a half, with the size it had before. It stays under
/// the pointer, as far from the nearer side as it was grabbed.
pub fn restored(placed: PanelRect, size: (f32, f32), pointer: (f32, f32)) -> PanelRect {
    let (width, height) = size;
    let from_left = (pointer.0 - placed.x).min(width * HALF);
    let from_right = (placed.right() - pointer.0).min(width * HALF);
    PanelRect {
        x: if pointer.0 - placed.x <= placed.width * HALF {
            pointer.0 - from_left
        } else {
            pointer.0 + from_right - width
        },
        y: placed.y,
        width,
        height,
    }
}

/// The half or quarter of the room the pointer asks for.
fn zone(pointer: (f32, f32), room: Room) -> Option<PanelRect> {
    let (x, y) = pointer;
    let width = room.width * HALF;
    let left = if x <= ZONE_REACH {
        0.0
    } else if x >= room.width - ZONE_REACH {
        width
    } else {
        return None;
    };
    let half = room.height * HALF;
    let (top, height) = if y < room.height * QUARTER_SHARE {
        (0.0, half)
    } else if y > room.height * (1.0 - QUARTER_SHARE) {
        (half, half)
    } else {
        (0.0, room.height)
    };
    Some(PanelRect {
        x: left,
        y: top,
        width,
        height,
    })
}

/// The nearest edge one of the moving edges of `span` sticks to.
///
/// `cross` is the panel on the other axis, `length` the room on this one, and
/// `moving` says whether the low and the high edge move. `limits` holds the
/// low edge when both move, else the edge that moves.
fn stick(
    span: Span,
    cross: Span,
    moving: (bool, bool),
    limits: Limits,
    length: f32,
    others: impl Iterator<Item = (Span, Span)>,
) -> Option<Stick> {
    let mut best: Option<Stick> = None;
    let mut offer = |edge: f32, at: f32, to: Option<Span>| {
        let shift = at - edge;
        let lands = if moving.0 { span.from + shift } else { at };
        let nearer = best.is_none_or(|best| shift.abs() < best.shift.abs());
        if shift.abs() <= SNAP_DISTANCE && nearer && limits.allow(lands) {
            best = Some(Stick { shift, at, to });
        }
    };
    if moving.0 {
        offer(span.from, 0.0, None);
    }
    if moving.1 {
        offer(span.to, length, None);
    }
    for (other, other_cross) in others {
        let beside = cross.near(other_cross);
        if moving.0 {
            offer(span.from, other.to, Some(other_cross));
            if beside {
                offer(span.from, other.from, Some(other_cross));
            }
        }
        if moving.1 {
            offer(span.to, other.from, Some(other_cross));
            if beside {
                offer(span.to, other.to, Some(other_cross));
            }
        }
    }
    best
}

fn stick_across(
    rect: PanelRect,
    moving: (bool, bool),
    limits: Limits,
    drag: &Drag,
) -> Option<Stick> {
    let others = drag
        .others
        .iter()
        .map(|other| (across(*other), down(*other)));
    let (span, cross) = (across(rect), down(rect));
    stick(span, cross, moving, limits, drag.room.width, others)
}

fn stick_down(rect: PanelRect, moving: (bool, bool), limits: Limits, drag: &Drag) -> Option<Stick> {
    let others = drag
        .others
        .iter()
        .map(|other| (down(*other), across(*other)));
    let (span, cross) = (down(rect), across(rect));
    stick(span, cross, moving, limits, drag.room.height, others)
}

/// The guides of the edges that stick, along both panels.
fn guides(rect: PanelRect, x: Option<Stick>, y: Option<Stick>) -> [Option<Guide>; 2] {
    let line = |axis, stick: Stick, own: Span| {
        let along = stick.to.map_or(own, |to| own.around(to));
        Guide {
            axis,
            at: stick.at,
            from: along.from,
            to: along.to,
        }
    };
    [
        x.map(|x| line(GuideAxis::Vertical, x, down(rect))),
        y.map(|y| line(GuideAxis::Horizontal, y, across(rect))),
    ]
}

fn moved(drag: &Drag, pointer: (f32, f32)) -> Landing {
    let mut rect = PanelRect {
        x: drag.start.x + drag.delta.0,
        y: drag.start.y + drag.delta.1,
        ..drag.start
    };
    rect = keep_in_reach(rect, drag.grab, drag.room);
    if !drag.magnet {
        return Landing {
            rect,
            ..Landing::default()
        };
    }
    let zone = zone(pointer, drag.room);
    if zone.is_some() {
        return Landing {
            rect,
            zone,
            ..Landing::default()
        };
    }
    let both = (true, true);
    let limits = reach_across(rect.width, drag.grab, drag.room);
    let x = stick_across(rect, both, limits, drag);
    let y = stick_down(rect, both, reach_down(drag.grab, drag.room), drag);
    rect.x += x.map_or(0.0, |x| x.shift);
    rect.y += y.map_or(0.0, |y| y.shift);
    Landing {
        rect,
        guides: guides(rect, x, y),
        zone: None,
    }
}

/// One axis of a resize: the span with its moving edge held to the limits,
/// and those limits.
fn stretch(
    span: Span,
    delta: f32,
    low: bool,
    low_edge: Limits,
    high_edge: Limits,
) -> (Span, Limits) {
    if low {
        let from = low_edge.hold(span.from + delta);
        (Span { from, ..span }, low_edge)
    } else {
        let to = high_edge.hold(span.to + delta);
        (Span { to, ..span }, high_edge)
    }
}

fn resized(drag: &Drag, edges: Edges, least: (f32, f32)) -> Landing {
    let Drag {
        start, grab, room, ..
    } = *drag;
    let mut rect = start;
    let (mut x, mut y) = (None, None);
    if edges.left || edges.right {
        // An edge stops at the room, unless it was outside already.
        let title = grab
            .from_left
            .map_or(f32::INFINITY, |area| room.width - REACH - area);
        let left = Limits {
            low: start.x.min(0.0),
            high: (start.right() - least.0).min(title),
        };
        let right = Limits {
            low: (start.x + least.0).max(REACH + grab.from_right),
            high: start.right().max(room.width),
        };
        let (span, limits) = stretch(across(start), drag.delta.0, edges.left, left, right);
        rect.x = span.from;
        rect.width = span.to - span.from;
        if drag.magnet {
            x = stick_across(rect, (edges.left, edges.right), limits, drag);
        }
    }
    if edges.top || edges.bottom {
        let top = Limits {
            low: 0.0,
            high: (start.bottom() - least.1).min(reach_down(grab, room).high),
        };
        let bottom = Limits {
            low: start.y + least.1,
            high: start.bottom().max(room.height),
        };
        let (span, limits) = stretch(down(start), drag.delta.1, edges.top, top, bottom);
        rect.y = span.from;
        rect.height = span.to - span.from;
        if drag.magnet {
            y = stick_down(rect, (edges.top, edges.bottom), limits, drag);
        }
    }
    let shift = x.map_or(0.0, |x| x.shift);
    if edges.left {
        rect.x += shift;
        rect.width -= shift;
    } else {
        rect.width += shift;
    }
    let shift = y.map_or(0.0, |y| y.shift);
    if edges.top {
        rect.y += shift;
        rect.height -= shift;
    } else {
        rect.height += shift;
    }
    Landing {
        rect,
        guides: guides(rect, x, y),
        zone: None,
    }
}

/// Where the drag puts the panel, with the guides and the half to show.
pub fn snap(drag: &Drag) -> Landing {
    match drag.mode {
        DragMode::Move { pointer } => moved(drag, pointer),
        DragMode::Resize { edges, least } => resized(drag, edges, least),
    }
}
