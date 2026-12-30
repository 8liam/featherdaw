//! Moving and resizing with the mouse, with the magnet.

use gpui::{App, Context, Modifiers, MouseDownEvent, Pixels, Point};
use studio_core::PanelGeometry;

use super::config::*;
use super::types::{FloatingPanel, FloatingPanelEvent, Gesture, PanelWindowState, Placed};
use crate::panel_snap::{
    Drag, DragMode, Edges, GrabArea, Landing, PanelRect, keep_in_reach, restored, snap,
};
use crate::theme::theme;

/// `geometry` at the place and size of `rect`.
fn at(rect: PanelRect, geometry: PanelGeometry) -> PanelGeometry {
    PanelGeometry {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        ..geometry
    }
}

fn rect(geometry: PanelGeometry) -> PanelRect {
    PanelRect {
        x: geometry.x,
        y: geometry.y,
        width: geometry.width,
        height: geometry.height,
    }
}

impl FloatingPanel {
    /// The part of the title bar that drags the panel.
    fn grab_area(&self, cx: &App) -> GrabArea {
        let menu = if self.on_menu.is_some() {
            BUTTON_SIZE + TITLE_GAP
        } else {
            0.0
        };
        let titled = self.header.is_none() || !self.title.is_empty();
        GrabArea {
            from_left: titled.then_some(BORDER + TITLE_PADDING + menu),
            from_right: BORDER + TITLE_PADDING + (BUTTON_SIZE + TITLE_GAP) * TITLE_BUTTONS,
            height: f32::from(theme(cx).sizes.panel_title_height) + BORDER * 2.0,
        }
    }

    /// Where the panel is drawn: its geometry, moved so that its title bar can
    /// be grabbed. The geometry stays, so a panel goes back to its place when
    /// the window grows again.
    pub fn shown_geometry(&self, cx: &App) -> PanelGeometry {
        let geometry = PanelGeometry {
            width: self.geometry.width.max(MIN_WIDTH),
            height: self.geometry.height.max(MIN_HEIGHT),
            ..self.geometry
        };
        let room = self.space.as_ref().and_then(|space| space.read(cx).room());
        match room {
            Some(room) => at(
                keep_in_reach(rect(geometry), self.grab_area(cx), room),
                geometry,
            ),
            None => geometry,
        }
    }

    /// `geometry`, with the height of the title bar while minimized.
    fn outline(&self, geometry: PanelGeometry, cx: &App) -> PanelRect {
        let mut outline = rect(geometry);
        if self.state == PanelWindowState::Minimized {
            outline.height = self.grab_area(cx).height;
        }
        outline
    }

    /// What the panel covers for the magnet of the others. A maximized panel
    /// has no edges of its own.
    pub(super) fn covered(&self, cx: &App) -> Option<PanelRect> {
        (self.state != PanelWindowState::Maximized)
            .then(|| self.outline(self.shown_geometry(cx), cx))
    }

    /// Starts a move, or a resize at `resize`.
    pub(super) fn begin(
        &mut self,
        event: &MouseDownEvent,
        resize: Option<Edges>,
        cx: &mut Context<Self>,
    ) {
        let allowed = match self.state {
            PanelWindowState::Normal => true,
            PanelWindowState::Minimized => resize.is_none(),
            PanelWindowState::Maximized => false,
        };
        if !allowed {
            return;
        }
        let shown = self.shown_geometry(cx);
        let before = self
            .placed
            .filter(|placed| resize.is_none() && placed.geometry == self.geometry);
        let origin = match (before, &self.space) {
            (Some(placed), Some(space)) => {
                let pointer = space.read(cx).local(event.position);
                at(restored(rect(shown), placed.size, pointer), shown)
            }
            _ => shown,
        };
        self.gesture = Some(Gesture {
            at: event.position,
            pointer: event.position,
            saved: self.geometry,
            shown,
            origin,
            resize,
            moving: false,
            landing: Landing::default(),
        });
        cx.stop_propagation();
        cx.notify();
    }

    /// Follows the pointer. Alt (Option) lets the panel go anywhere.
    pub(super) fn drag_to(
        &mut self,
        pointer: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(mut gesture) = self.gesture else {
            return;
        };
        let delta = pointer - gesture.at;
        gesture.pointer = pointer;
        // A click that slips a little must not pull a panel to an edge.
        gesture.moving |= f32::from(delta.x).hypot(f32::from(delta.y)) >= DRAG_START;
        if !gesture.moving {
            return;
        }
        // An owner without a space has no room to stick to.
        let space = self.space.as_ref().map(|space| space.read(cx));
        let others = space.map_or(Vec::new(), |space| space.others(&cx.weak_entity(), cx));
        let room = space.and_then(|space| space.room());
        let pointer = space.map_or((0.0, 0.0), |space| space.local(pointer));
        let landing = snap(&Drag {
            start: self.outline(gesture.origin, cx),
            delta: (f32::from(delta.x), f32::from(delta.y)),
            mode: match gesture.resize {
                Some(edges) => DragMode::Resize {
                    edges,
                    least: (MIN_WIDTH, MIN_HEIGHT),
                },
                None => DragMode::Move { pointer },
            },
            grab: self.grab_area(cx),
            others: &others,
            room: room.unwrap_or_default(),
            magnet: room.is_some() && !modifiers.alt,
        });
        let mut geometry = at(landing.rect, gesture.origin);
        if self.state == PanelWindowState::Minimized {
            geometry.height = gesture.origin.height;
        }
        if geometry != self.geometry || landing != gesture.landing {
            self.geometry = geometry;
            cx.notify();
        }
        gesture.landing = landing;
        self.gesture = Some(gesture);
    }

    /// Alt went down or up while the pointer rests.
    pub(super) fn drag_modifiers(&mut self, modifiers: Modifiers, cx: &mut Context<Self>) {
        if let Some(gesture) = self.gesture {
            self.drag_to(gesture.pointer, modifiers, cx);
        }
    }

    /// Ends the gesture, and fills the half or quarter it asked for.
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        cx.notify();
        if !gesture.moving {
            return;
        }
        self.placed = None;
        if let Some(zone) = gesture.landing.zone {
            self.geometry = at(zone, gesture.origin);
            self.placed = Some(Placed {
                geometry: self.geometry,
                size: (gesture.origin.width, gesture.origin.height),
            });
            if self.state == PanelWindowState::Minimized {
                self.state = PanelWindowState::Normal;
                cx.emit(FloatingPanelEvent::StateChanged(self.state));
            }
        }
        if self.geometry == gesture.shown {
            // Back where it was: nothing to save.
            self.geometry = gesture.saved;
            return;
        }
        cx.emit(if gesture.resize.is_some() {
            FloatingPanelEvent::Resized(self.geometry)
        } else {
            FloatingPanelEvent::Moved(self.geometry)
        });
    }
}
