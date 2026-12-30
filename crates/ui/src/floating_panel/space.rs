//! The area panels float in: which panels it shows and how large it is. Draws
//! the guides and the half a dragged panel would fill, over the panels.

use gpui::{
    App, Bounds, Context, Entity, Hsla, IntoElement, Pixels, Point, Render, Size, Styled as _,
    WeakEntity, Window, canvas, point, px, size,
};

use super::config::{CORNER, GUIDE_WIDTH, ZONE_BORDER, ZONE_FILL_OPACITY};
use super::resize::cursor;
use super::types::{FloatingPanel, PanelSpace};
use crate::panel_snap::{Guide, GuideAxis, Landing, PanelRect, Room};
use crate::theme::theme;

impl PanelSpace {
    /// The panels on show, in any order. The owner calls this when it draws them.
    pub fn set_shown<'a>(&mut self, panels: impl Iterator<Item = &'a Entity<FloatingPanel>>) {
        self.shown.clear();
        self.shown.extend(panels.map(Entity::downgrade));
    }

    /// The size of the area, once it has been drawn.
    pub(super) fn room(&self) -> Option<Room> {
        self.bounds.map(|bounds| Room {
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        })
    }

    /// A place in the window, counted from the corner of the area.
    pub(super) fn local(&self, at: Point<Pixels>) -> (f32, f32) {
        let at = at - self.bounds.map_or(Point::default(), |bounds| bounds.origin);
        (f32::from(at.x), f32::from(at.y))
    }

    /// What the panels other than `moving` cover.
    pub(super) fn others(&self, moving: &WeakEntity<FloatingPanel>, cx: &App) -> Vec<PanelRect> {
        self.shown
            .iter()
            .filter(|panel| *panel != moving)
            .filter_map(WeakEntity::upgrade)
            .filter_map(|panel| panel.read(cx).covered(cx))
            .collect()
    }
}

/// `rect` in the window, for an area at `origin`.
fn placed(rect: PanelRect, origin: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        origin + point(px(rect.x), px(rect.y)),
        size(px(rect.width), px(rect.height)),
    )
}

/// The line of a guide, moved inside when it runs along a side of the room.
fn line(guide: Guide, room: Size<Pixels>) -> PanelRect {
    let across = |length: Pixels| {
        (guide.at - GUIDE_WIDTH / 2.0)
            .min(f32::from(length) - GUIDE_WIDTH)
            .max(0.0)
    };
    let along = guide.to - guide.from;
    match guide.axis {
        GuideAxis::Vertical => PanelRect {
            x: across(room.width),
            y: guide.from,
            width: GUIDE_WIDTH,
            height: along,
        },
        GuideAxis::Horizontal => PanelRect {
            x: guide.from,
            y: across(room.height),
            width: along,
            height: GUIDE_WIDTH,
        },
    }
}

fn paint(landing: &Landing, bounds: Bounds<Pixels>, accent: Hsla, window: &mut Window) {
    if let Some(zone) = landing.zone {
        window.paint_quad(gpui::quad(
            placed(zone, bounds.origin),
            px(CORNER),
            accent.opacity(ZONE_FILL_OPACITY),
            px(ZONE_BORDER),
            accent,
            gpui::BorderStyle::default(),
        ));
    }
    for guide in landing.guides.into_iter().flatten() {
        let line = placed(line(guide, bounds.size), bounds.origin);
        window.paint_quad(gpui::fill(line, accent));
    }
}

impl Render for PanelSpace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = theme(cx).colors.accent;
        let known = self.bounds;
        let space = cx.weak_entity();
        // Only a panel on show counts: one that is closed under the pointer
        // leaves nothing behind.
        let gesture = self
            .shown
            .iter()
            .filter_map(WeakEntity::upgrade)
            .find_map(|panel| panel.read(cx).gesture);
        canvas(
            move |bounds, _, cx| {
                if known != Some(bounds) {
                    // The panels are laid out by now. They come back into the
                    // new area in the next frame.
                    cx.defer(move |cx| {
                        let _ = space.update(cx, |space, cx| {
                            space.bounds = Some(bounds);
                            cx.notify();
                        });
                    });
                }
            },
            move |bounds, (), window, _| {
                let Some(gesture) = gesture else { return };
                paint(&gesture.landing, bounds, accent, window);
                if let Some(edges) = gesture.resize {
                    window.set_window_cursor_style(cursor(edges));
                }
            },
        )
        // Its place in the flow is under the owner's other content.
        .absolute()
        .inset_0()
    }
}
