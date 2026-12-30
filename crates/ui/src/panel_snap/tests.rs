//! Panel snapping, on rectangles alone.

use super::*;

const ROOM: Room = Room {
    width: 1200.0,
    height: 800.0,
};
/// A panel whose title drags over its whole length.
const TITLED: GrabArea = GrabArea {
    from_left: Some(7.0),
    from_right: 67.0,
    height: 32.0,
};
/// A panel with controls in its title bar.
const HEADED: GrabArea = GrabArea {
    from_left: None,
    ..TITLED
};
const LEAST: (f32, f32) = (240.0, 120.0);
/// Far from every side of the room.
const MIDDLE: (f32, f32) = (600.0, 400.0);
const NONE: Edges = Edges {
    left: false,
    top: false,
    right: false,
    bottom: false,
};
const LEFT: Edges = Edges { left: true, ..NONE };
const TOP: Edges = Edges { top: true, ..NONE };
const RIGHT: Edges = Edges {
    right: true,
    ..NONE
};
const BOTTOM: Edges = Edges {
    bottom: true,
    ..NONE
};
const TOP_LEFT: Edges = Edges { top: true, ..LEFT };
const BOTTOM_RIGHT: Edges = Edges {
    bottom: true,
    ..RIGHT
};

fn rect(x: f32, y: f32, width: f32, height: f32) -> PanelRect {
    PanelRect {
        x,
        y,
        width,
        height,
    }
}

fn drag(start: PanelRect, delta: (f32, f32), others: &[PanelRect]) -> Drag<'_> {
    Drag {
        start,
        delta,
        mode: DragMode::Move { pointer: MIDDLE },
        grab: TITLED,
        others,
        room: ROOM,
        magnet: true,
    }
}

fn resize(start: PanelRect, delta: (f32, f32), edges: Edges, others: &[PanelRect]) -> Drag<'_> {
    Drag {
        mode: DragMode::Resize {
            edges,
            least: LEAST,
        },
        ..drag(start, delta, others)
    }
}

#[test]
fn a_panel_sticks_to_the_room_on_each_axis_alone() {
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let landing = snap(&drag(start, (-92.0, 50.0), &[]));
    assert_eq!(landing.rect, rect(0.0, 150.0, 300.0, 200.0));
    let guide = Guide {
        axis: GuideAxis::Vertical,
        at: 0.0,
        from: 150.0,
        to: 350.0,
    };
    assert_eq!(landing.guides, [Some(guide), None]);
    let landing = snap(&drag(start, (795.0, 495.0), &[]));
    assert_eq!(landing.rect, rect(900.0, 600.0, 300.0, 200.0));
    assert!(landing.guides.iter().all(Option::is_some));
}

#[test]
fn ten_points_stick_and_more_do_not() {
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let left = |delta| snap(&drag(start, (delta, 0.0), &[])).rect.x;
    assert_eq!(left(-90.0), 0.0);
    assert_eq!(left(-89.0), 11.0);
    assert_eq!(left(-110.0), 0.0);
    assert_eq!(left(-111.0), -11.0);
}

#[test]
fn panels_go_side_by_side_without_a_gap() {
    let other = [rect(500.0, 90.0, 300.0, 300.0)];
    let start = rect(100.0, 300.0, 300.0, 200.0);
    let landing = snap(&drag(start, (94.0, 0.0), &other));
    assert_eq!(landing.rect.right(), 500.0);
    // The guide runs along both panels.
    let guide = landing.guides[0].unwrap();
    assert_eq!((guide.at, guide.from, guide.to), (500.0, 90.0, 500.0));
    // Also when the other panel is nowhere near on the other axis.
    let far = [rect(500.0, 0.0, 300.0, 100.0)];
    assert_eq!(snap(&drag(start, (94.0, 0.0), &far)).rect.right(), 500.0);
}

#[test]
fn equal_edges_line_up_only_when_the_panels_touch() {
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let touching = [rect(500.0, 308.0, 400.0, 200.0)];
    let landing = snap(&drag(start, (405.0, 0.0), &touching));
    assert_eq!((landing.rect.x, landing.rect.bottom()), (500.0, 308.0));
    let apart = [rect(500.0, 330.0, 400.0, 200.0)];
    let landing = snap(&drag(start, (405.0, 0.0), &apart));
    assert_eq!(landing.rect.x, 505.0);
    assert_eq!(landing.guides, [None, None]);
}

#[test]
fn the_nearest_edge_wins() {
    let others = [
        rect(500.0, 100.0, 200.0, 200.0),
        rect(507.0, 100.0, 200.0, 200.0),
    ];
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let right = |delta| snap(&drag(start, (delta, 0.0), &others)).rect.right();
    assert_eq!(right(105.0), 507.0);
    assert_eq!(right(102.0), 500.0);
}

#[test]
fn without_the_magnet_nothing_sticks_and_no_half_is_offered() {
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let landing = snap(&Drag {
        magnet: false,
        mode: DragMode::Move {
            pointer: (0.0, 400.0),
        },
        ..drag(start, (-95.0, -95.0), &[])
    });
    assert_eq!(landing.rect, rect(5.0, 5.0, 300.0, 200.0));
    assert_eq!((landing.guides, landing.zone), ([None, None], None));
    let landing = snap(&Drag {
        magnet: false,
        ..resize(start, (795.0, 0.0), RIGHT, &[])
    });
    assert_eq!(landing.rect.width, 1095.0);
}

#[test]
fn the_pointer_at_a_side_asks_for_a_half_or_a_quarter() {
    let start = rect(100.0, 100.0, 300.0, 200.0);
    let zone = |pointer| {
        let landing = snap(&Drag {
            mode: DragMode::Move { pointer },
            ..drag(start, (3.0, 0.0), &[])
        });
        // The panel itself keeps following the pointer until it is let go.
        assert_eq!(landing.rect.x, 103.0);
        landing.zone
    };
    let left = rect(0.0, 0.0, 600.0, 800.0);
    let bottom_right = rect(600.0, 400.0, 600.0, 400.0);
    assert_eq!(zone((0.0, 400.0)), Some(left));
    assert_eq!(zone((-40.0, 400.0)), Some(left));
    assert_eq!(zone((1199.0, 400.0)), Some(rect(600.0, 0.0, 600.0, 800.0)));
    assert_eq!(zone((0.0, 10.0)), Some(rect(0.0, 0.0, 600.0, 400.0)));
    assert_eq!(zone((1200.0, 790.0)), Some(bottom_right));
    assert_eq!(zone((5.0, 10.0)), None);
    assert_eq!(zone((600.0, 0.0)), None);
}

#[test]
fn every_edge_resizes_and_sticks() {
    let start = rect(200.0, 200.0, 400.0, 300.0);
    let cases = [
        (LEFT, (-195.0, 50.0), rect(0.0, 200.0, 600.0, 300.0)),
        (TOP, (50.0, -193.0), rect(200.0, 0.0, 400.0, 500.0)),
        (RIGHT, (592.0, 50.0), rect(200.0, 200.0, 1000.0, 300.0)),
        (BOTTOM, (50.0, 305.0), rect(200.0, 200.0, 400.0, 600.0)),
        (TOP_LEFT, (-50.0, -195.0), rect(150.0, 0.0, 450.0, 500.0)),
        (
            BOTTOM_RIGHT,
            (595.0, 60.0),
            rect(200.0, 200.0, 1000.0, 360.0),
        ),
    ];
    for (edges, delta, wanted) in cases {
        let landing = snap(&resize(start, delta, edges, &[]));
        assert_eq!(landing.rect, wanted, "{edges:?}");
        assert!(landing.guides.iter().any(Option::is_some), "{edges:?}");
    }
    let beside = [rect(700.0, 200.0, 200.0, 200.0)];
    let landing = snap(&resize(start, (108.0, 0.0), RIGHT, &beside));
    assert_eq!(landing.rect.right(), 700.0);
}

#[test]
fn a_resize_keeps_the_least_size_and_the_far_edge() {
    let start = rect(200.0, 200.0, 400.0, 300.0);
    // An edge that would make the panel too small does not stick.
    let near = [rect(100.0, 100.0, 268.0, 288.0)];
    let landing = snap(&resize(start, (900.0, 900.0), TOP_LEFT, &near));
    assert_eq!(landing.rect, rect(360.0, 380.0, 240.0, 120.0));
    assert_eq!(landing.guides, [None, None]);
}

#[test]
fn a_resize_stops_at_the_room() {
    let start = rect(200.0, 200.0, 400.0, 300.0);
    let grown = snap(&resize(start, (2000.0, 2000.0), BOTTOM_RIGHT, &[])).rect;
    assert_eq!((grown.right(), grown.bottom()), (1200.0, 800.0));
    let grown = snap(&resize(start, (-2000.0, -2000.0), TOP_LEFT, &[])).rect;
    assert_eq!((grown.x, grown.y), (0.0, 0.0));
}

#[test]
fn the_title_bar_stays_in_reach() {
    const FAR: f32 = 5000.0;
    let start = rect(100.0, 100.0, 500.0, 300.0);
    for grab in [TITLED, HEADED] {
        for delta in [(-FAR, 0.0), (FAR, 0.0), (0.0, -FAR), (0.0, FAR)] {
            let panel = snap(&Drag {
                grab,
                ..drag(start, delta, &[])
            })
            .rect;
            assert!(panel.y >= 0.0 && panel.y + grab.height <= ROOM.height);
            // Some of the area that drags is inside.
            let end = (panel.right() - grab.from_right).min(ROOM.width);
            let begin = match grab.from_left {
                Some(left) => panel.x + left,
                None => panel.right() - grab.from_right - 48.0,
            };
            assert!(end - begin.max(0.0) >= 24.0, "{grab:?} {delta:?} {panel:?}");
        }
        assert_eq!(keep_in_reach(start, grab, ROOM), start);
    }
}

#[test]
fn a_resize_never_takes_the_title_bar_out_of_reach() {
    let start = rect(-400.0, 100.0, 700.0, 300.0);
    let panel = snap(&resize(start, (-2000.0, 0.0), RIGHT, &[])).rect;
    assert_eq!(panel.right(), 91.0);
    let start = rect(100.0, 700.0, 300.0, 400.0);
    let panel = snap(&resize(start, (0.0, 2000.0), TOP, &[])).rect;
    assert_eq!(panel.y, ROOM.height - TITLED.height);
}

#[test]
fn an_edge_out_of_reach_does_not_attract() {
    // Next to this panel the title bar would leave the room.
    let other = [rect(700.0, 100.0, 480.0, 300.0)];
    let start = rect(500.0, 100.0, 400.0, 300.0);
    let landing = snap(&drag(start, (5000.0, 0.0), &other));
    assert_eq!(landing.rect.x, ROOM.width - 24.0 - 7.0);
    assert_eq!(landing.guides[0], None);
}

#[test]
fn a_room_smaller_than_the_panel_shows_the_end_of_its_title_bar() {
    let room = Room {
        width: 80.0,
        height: 20.0,
    };
    let panel = keep_in_reach(rect(500.0, 500.0, 400.0, 300.0), HEADED, room);
    assert_eq!((panel.right(), panel.y), (147.0, 0.0));
}

#[test]
fn a_panel_gets_its_size_back_under_the_pointer() {
    let half = rect(600.0, 0.0, 600.0, 800.0);
    let back = |x| restored(half, (400.0, 300.0), (x, 10.0));
    // Grabbed 80 points from its right end, then 50 from its left.
    assert_eq!(back(1120.0), rect(800.0, 0.0, 400.0, 300.0));
    assert_eq!(back(650.0), rect(600.0, 0.0, 400.0, 300.0));
    for x in [850.0, 950.0] {
        assert!(back(x).x < x && x < back(x).right());
    }
}
