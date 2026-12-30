//! Dragging and resizing panels in the real window: the magnet, halves and
//! quarters, and panels that stay in reach.

use gpui::{Bounds, Pixels, Point};
use studio_ui::PanelWindowState;

use super::*;

/// From a panel's corner to a point on its title bar's grab area.
const TITLE_Y: f32 = 12.0;
/// From a panel's right edge to the middle of its minimize button.
const MINIMIZE_FROM_RIGHT: f32 = 55.0;
/// Inside the strip that resizes, past the panel's border.
const EDGE: f32 = 3.0;
pub(super) const PLAIN: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};
const ALT: Modifiers = Modifiers { alt: true, ..PLAIN };

impl Harness<'_> {
    pub(super) fn desk(&mut self) -> Bounds<Pixels> {
        self.cx.debug_bounds("desk").unwrap()
    }

    /// Where a panel is drawn, which is inside the desk even when its saved
    /// place is not.
    fn shown(&mut self, kind: PanelKind) -> PanelGeometry {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            let frame = &workspace.read(cx).floating(kind).unwrap().frame;
            frame.read(cx).shown_geometry(cx)
        })
    }

    fn state(&mut self, kind: PanelKind) -> PanelWindowState {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            let frame = &workspace.read(cx).floating(kind).unwrap().frame;
            frame.read(cx).window_state()
        })
    }

    /// A point on the panel's title bar that drags it.
    fn title(&mut self, kind: PanelKind) -> Point<Pixels> {
        let panel = self.shown(kind);
        self.on_desk(
            panel.x + panel.width - TITLE_GRAB_FROM_RIGHT,
            panel.y + TITLE_Y,
        )
    }

    fn minimize(&mut self, kind: PanelKind) {
        let panel = self.shown(kind);
        let button = self.on_desk(
            panel.x + panel.width - MINIMIZE_FROM_RIGHT,
            panel.y + TITLE_Y,
        );
        self.cx.simulate_click(button, PLAIN);
        self.settle();
        assert_eq!(self.state(kind), PanelWindowState::Minimized);
    }

    fn on_desk(&mut self, x: f32, y: f32) -> Point<Pixels> {
        self.desk().origin + point(px(x), px(y))
    }

    fn press_at(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_down(at, MouseButton::Left, PLAIN);
    }

    fn pull(&mut self, to: Point<Pixels>, modifiers: Modifiers) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, modifiers);
    }

    fn let_go(&mut self, at: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
        self.settle();
    }

    pub(super) fn drag_by(&mut self, from: Point<Pixels>, delta: (f32, f32), modifiers: Modifiers) {
        let to = from + point(px(delta.0), px(delta.1));
        self.press_at(from);
        self.pull(
            from + point(px(delta.0 / 2.0), px(delta.1 / 2.0)),
            modifiers,
        );
        self.pull(to, modifiers);
        self.let_go(to, modifiers);
    }
}

fn place(panel: PanelGeometry) -> [f32; 4] {
    [panel.x, panel.y, panel.width, panel.height]
}

#[gpui::test]
fn a_dragged_panel_sticks_to_the_room_and_to_other_panels(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let start = app.geometry(rack);
    let history = app.history_len();
    let title = app.title(rack);
    app.drag_by(title, (6.0 - start.x, -100.0), PLAIN);
    let moved = app.geometry(rack);
    assert_eq!((moved.x, moved.y), (0.0, start.y - 100.0));
    assert_eq!(app.history_len(), history + 1);

    // The piano roll goes against its right side.
    app.keys("f7");
    let roll = app.geometry(PanelKind::PianoRoll);
    let title = app.title(PanelKind::PianoRoll);
    app.drag_by(title, (moved.width - 7.0 - roll.x, 30.0), PLAIN);
    let roll = app.geometry(PanelKind::PianoRoll);
    assert_eq!((roll.x, roll.y), (moved.x + moved.width, 90.0));

    // Undo takes back one drag at a time.
    app.keys("secondary-alt-z");
    app.keys("secondary-alt-z");
    assert_eq!(place(app.geometry(rack)), place(start));
}

#[gpui::test]
fn a_closed_panel_does_not_attract_and_a_minimized_one_does_with_its_bar(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let start = app.geometry(rack);
    let roll = app.geometry(PanelKind::PianoRoll);
    // The piano roll is closed: 5 points from its left edge nothing happens.
    let title = app.title(rack);
    let delta = roll.x - 5.0 - start.x - start.width;
    app.drag_by(title, (delta, -20.0), PLAIN);
    assert_eq!(app.geometry(rack).x, start.x + delta);
    app.keys("f7");
    app.minimize(PanelKind::PianoRoll);
    // The top of the rack goes under the bar the piano roll shows.
    let title = app.title(rack);
    let bar = roll.y
        + app
            .cx
            .update(|_, cx| f32::from(studio_ui::theme(cx).sizes.panel_title_height) + 2.0);
    let now = app.geometry(rack);
    app.drag_by(title, (-30.0, bar + 6.0 - now.y), PLAIN);
    assert_eq!(app.geometry(rack).y, bar);
}

#[gpui::test]
fn every_edge_and_corner_resizes_and_sticks(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let kind = PanelKind::PianoRoll;
    app.keys("f6");
    app.keys("f7");
    let start = app.geometry(kind);
    let [x, y, width, height] = place(start);
    let desk = app.desk().size;
    let (right, bottom) = (x + width, y + height);
    let (far_right, far_bottom) = (f32::from(desk.width), f32::from(desk.height));
    let cases = [
        // Left, right, top and bottom edge to the side of the room.
        (
            (x + EDGE, y + 300.0),
            (6.0 - x, 0.0),
            [0.0, y, right, height],
        ),
        (
            (right - EDGE, y + 300.0),
            (far_right - 6.0 - right, 0.0),
            [x, y, far_right - x, height],
        ),
        (
            (x + 300.0, y + EDGE),
            (0.0, 6.0 - y),
            [x, 0.0, width, bottom],
        ),
        (
            (x + 300.0, bottom - EDGE),
            (0.0, far_bottom - 6.0 - bottom),
            [x, y, width, far_bottom - y],
        ),
        // The corners move two edges.
        (
            (x + EDGE, y + EDGE),
            (-40.0, -30.0),
            [x - 40.0, y - 30.0, width + 40.0, height + 30.0],
        ),
        (
            (right - EDGE, y + EDGE),
            (-40.0, 30.0),
            [x, y + 30.0, width - 40.0, height - 30.0],
        ),
        (
            (x + EDGE, bottom - EDGE),
            (40.0, -30.0),
            [x + 40.0, y, width - 40.0, height - 30.0],
        ),
        (
            (right - 8.0, bottom - 8.0),
            (-40.0, -30.0),
            [x, y, width - 40.0, height - 30.0],
        ),
    ];
    for (from, delta, wanted) in cases {
        let history = app.history_len();
        let from = app.on_desk(from.0, from.1);
        app.drag_by(from, delta, PLAIN);
        assert_eq!(place(app.geometry(kind)), wanted, "{delta:?}");
        // The right edge was at the side already: back in place, nothing to undo.
        let steps = usize::from(wanted != place(start));
        assert_eq!(app.history_len(), history + steps, "{delta:?}");
        if steps > 0 {
            app.keys("secondary-alt-z");
        }
        assert_eq!(place(app.geometry(kind)), place(start));
    }
}

#[gpui::test]
fn the_pointer_at_a_side_fills_a_half_and_the_next_move_gives_the_size_back(
    cx: &mut TestAppContext,
) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let start = app.geometry(rack);
    let desk = app.desk().size;
    let (width, height) = (f32::from(desk.width), f32::from(desk.height));
    let history = app.history_len();

    let title = app.title(rack);
    let side = app.on_desk(width, height / 2.0);
    app.press_at(title);
    app.pull(side, PLAIN);
    // The outline shows, the panel is not there yet.
    assert_eq!(app.geometry(rack).width, start.width);
    app.let_go(side, PLAIN);
    assert_eq!(
        place(app.geometry(rack)),
        [width / 2.0, 0.0, width / 2.0, height]
    );
    assert_eq!(app.history_len(), history + 1);

    // A click on the title bar changes nothing.
    let title = app.title(rack);
    app.drag_by(title, (1.0, 1.0), PLAIN);
    assert_eq!(app.geometry(rack).width, width / 2.0);
    assert_eq!(app.history_len(), history + 1);

    app.drag_by(title, (-300.0, 150.0), PLAIN);
    let back = app.geometry(rack);
    assert_eq!((back.width, back.height), (start.width, start.height));
    // It is still under the pointer.
    assert_eq!(back.x, width - 300.0 - start.width);
    assert_eq!(app.history_len(), history + 2);

    // Near a corner it is a quarter.
    let title = app.title(rack);
    let corner = app.on_desk(0.0, height - 5.0);
    app.press_at(title);
    app.pull(corner, PLAIN);
    app.let_go(corner, PLAIN);
    assert_eq!(
        place(app.geometry(rack)),
        [0.0, height / 2.0, width / 2.0, height / 2.0]
    );
    // Undo puts it back, and it keeps that size when it moves on.
    app.keys("secondary-alt-z");
    assert_eq!(place(app.geometry(rack)), place(back));
    let title = app.title(rack);
    app.drag_by(title, (-30.0, 30.0), PLAIN);
    assert_eq!(app.geometry(rack).width, start.width);
}

#[gpui::test]
fn alt_lets_a_panel_go_anywhere(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let start = app.geometry(rack);
    let title = app.title(rack);
    app.drag_by(title, (6.0 - start.x, -100.0), ALT);
    assert_eq!(app.geometry(rack).x, 6.0);

    // Pressed while the pointer rests, it lets go of the edge at once.
    let title = app.title(rack);
    app.press_at(title);
    let to = title + point(px(-4.0), px(0.0));
    app.pull(to, PLAIN);
    assert_eq!(app.geometry(rack).x, 0.0);
    app.cx.simulate_modifiers_change(ALT);
    assert_eq!(app.geometry(rack).x, 2.0);
    app.cx.simulate_modifiers_change(PLAIN);
    assert_eq!(app.geometry(rack).x, 0.0);
    app.let_go(to, PLAIN);

    // No half either.
    let title = app.title(rack);
    let desk = app.desk().size;
    let side = app.on_desk(f32::from(desk.width), 300.0);
    app.press_at(title);
    app.pull(side, ALT);
    app.let_go(side, ALT);
    assert_eq!(app.geometry(rack).width, start.width);
}

#[gpui::test]
fn a_minimized_panel_opens_when_it_fills_a_half(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    app.minimize(rack);
    let title = app.title(rack);
    app.drag_by(title, (40.0, -200.0), PLAIN);
    assert_eq!(app.state(rack), PanelWindowState::Minimized);
    let title = app.title(rack);
    let side = app.on_desk(0.0, 300.0);
    app.press_at(title);
    app.pull(side, PLAIN);
    app.let_go(side, PLAIN);
    assert_eq!(app.state(rack), PanelWindowState::Normal);
    assert_eq!(app.geometry(rack).x, 0.0);
}

#[gpui::test]
fn a_panel_stays_in_reach_when_the_room_shrinks_and_after_opening(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let start = app.geometry(rack);
    let history = app.history_len();
    let inside = |app: &mut Harness| {
        let at = app.title(rack);
        let desk = app.desk();
        assert!(desk.contains(&at), "{at:?} is outside {desk:?}");
        at
    };
    app.cx.simulate_resize(gpui::size(px(600.0), px(420.0)));
    app.settle();
    let at = inside(&mut app);
    // Its place is kept for when the window grows again.
    assert_eq!(place(app.geometry(rack)), place(start));
    assert_eq!(app.history_len(), history);
    app.cx.simulate_resize(gpui::size(px(1440.0), px(900.0)));
    app.settle();
    assert_eq!(place(app.shown(rack)), place(start));
    app.cx.simulate_resize(gpui::size(px(600.0), px(420.0)));
    app.settle();
    // And it can be dragged from where it shows.
    app.drag_by(at, (-20.0, -40.0), ALT);
    assert_ne!(place(app.geometry(rack)), place(start));
    app.cx.simulate_resize(gpui::size(px(1440.0), px(900.0)));
    app.settle();

    // Far outside in the project, as an older version could leave it.
    app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let mut layout = store.project().panels.clone();
            for panel in &mut layout.panels {
                (panel.x, panel.y) = (5000.0, 4000.0);
            }
            store.apply(Edit::SetPanelLayout { layout }, cx).unwrap();
        });
    });
    app.settle();
    assert_eq!(app.geometry(rack).x, 5000.0);
    inside(&mut app);

    // A drag past every side ends in reach.
    for delta in [(-3000.0, 0.0), (0.0, 3000.0), (3000.0, 0.0), (0.0, -3000.0)] {
        let at = app.title(rack);
        app.drag_by(at, delta, ALT);
        inside(&mut app);
    }
}

#[gpui::test]
fn a_panel_closed_during_a_drag_lets_go(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let rack = PanelKind::ChannelRack;
    let title = app.title(rack);
    app.press_at(title);
    app.pull(title + point(px(30.0), px(-30.0)), PLAIN);
    app.keys("f6");
    assert!(!app.visible(rack));
    app.let_go(title, PLAIN);
    app.keys("f6");
    // The pointer comes back without a button.
    app.cx.simulate_mouse_move(title, None, PLAIN);
    let place_now = place(app.geometry(rack));
    app.pull(title + point(px(90.0), px(-90.0)), PLAIN);
    assert_eq!(place(app.geometry(rack)), place_now);
}
