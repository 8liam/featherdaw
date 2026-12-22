//! Mouse and wheel on the key grid.

use std::collections::BTreeSet;

use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent,
    Window, px,
};

use super::config::*;
use super::types::{Drag, DragKind, Edge, PitchEditor, View};
use super::voice::{move_notes, stretch_note};

impl View {
    /// The x of a frame of the result.
    pub(super) fn x(&self, frame: f64, grid: Bounds<Pixels>) -> f32 {
        let share = (frame - self.start) / self.frames.max(1.0);
        f32::from(grid.left()) + (share * f64::from(f32::from(grid.size.width))) as f32
    }

    /// The y of a pitch.
    pub(super) fn y(&self, key: f32, grid: Bounds<Pixels>) -> f32 {
        f32::from(grid.top()) + (self.top - key) * self.row
    }

    /// The frame of the result under `x`, 0 before the start.
    pub(super) fn frame(&self, x: Pixels, grid: Bounds<Pixels>) -> usize {
        let share = f32::from(x - grid.left()) / f32::from(grid.size.width).max(1.0);
        (self.start + f64::from(share) * self.frames).round() as usize
    }

    /// The pitch under `y`.
    pub(super) fn key(&self, y: Pixels, grid: Bounds<Pixels>) -> f32 {
        self.top - f32::from(y - grid.top()) / self.row
    }
}

impl PitchEditor {
    /// The note under `at`, with the end of it that `at` grabs.
    pub(super) fn hit(&self, at: Point<Pixels>) -> Option<(usize, Option<Edge>)> {
        let (voice, grid) = (self.voice.as_ref()?, self.grid.get());
        let key = self.view.key(at.y, grid);
        let x = f32::from(at.x);
        voice
            .doc
            .notes
            .iter()
            .enumerate()
            .find_map(|(index, note)| {
                let left = self.view.x(note.out_start as f64, grid);
                let right = self.view.x(note.out_end as f64, grid);
                let near = (voice.doc.target(note) - key).abs() <= GRAB_ROWS;
                if !near || !(left..right).contains(&x) {
                    return None;
                }
                let reach = EDGE_PIXELS.min((right - left) * EDGE_SHARE);
                let edge = if x < left + reach {
                    Some(Edge::Start)
                } else if x >= right - reach {
                    Some(Edge::End)
                } else {
                    None
                };
                Some((index, edge))
            })
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.finish_drag(cx);
        let hit = self.hit(event.position);
        if event.click_count == 2
            && let Some((index, _)) = hit
        {
            let at = self.view.frame(event.position.x, self.grid.get());
            self.split(index, Some(at), cx);
            return;
        }
        let kind = match hit {
            Some((index, Some(edge))) => {
                self.selection = [index].into();
                DragKind::Edge(index, edge)
            }
            Some((index, None)) => {
                if event.modifiers.shift {
                    if !self.selection.remove(&index) {
                        self.selection.insert(index);
                    }
                } else if !self.selection.contains(&index) {
                    self.selection = [index].into();
                }
                DragKind::Pitch(index)
            }
            None => {
                if !event.modifiers.shift {
                    self.selection.clear();
                }
                DragKind::Marquee
            }
        };
        self.drag = Some(Drag {
            kind,
            from: event.position,
            moved: false,
        });
        cx.notify();
    }

    pub(super) fn mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(mut drag) = self.drag else {
            let over = matches!(self.hit(event.position), Some((_, Some(_))));
            if over != self.over_edge {
                self.over_edge = over;
                cx.notify();
            }
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.finish_drag(cx);
            return;
        }
        let away = event.position - drag.from;
        let distance = f32::from(away.x).hypot(f32::from(away.y));
        if !drag.moved && distance < DRAG_THRESHOLD {
            return;
        }
        drag.moved = true;
        self.drag = Some(drag);
        let grid = self.grid.get();
        let Some(voice) = self.voice.as_mut() else {
            return;
        };
        // A move past the last key leaves the notes where they were.
        let _ = match drag.kind {
            DragKind::Pitch(index) => {
                let keys = -f32::from(away.y) / self.view.row;
                let notes = &self.selection;
                let free = event.modifiers.alt;
                voice.drag(|doc| move_notes(doc, notes, index, keys, free))
            }
            DragKind::Edge(index, edge) => {
                let frame = self.view.frame(event.position.x, grid);
                voice.drag(|doc| stretch_note(doc, index, edge, frame))
            }
            DragKind::Marquee => {
                self.selection = self.notes_between(drag.from, event.position);
                Ok(())
            }
        };
        cx.notify();
    }

    /// The notes a rectangle between two points touches.
    fn notes_between(&self, a: Point<Pixels>, b: Point<Pixels>) -> BTreeSet<usize> {
        let Some(voice) = self.voice.as_ref() else {
            return BTreeSet::new();
        };
        let grid = self.grid.get();
        let frames = self.view.frame(a.x.min(b.x), grid)..=self.view.frame(a.x.max(b.x), grid);
        let keys = self.view.key(a.y.max(b.y), grid)..=self.view.key(a.y.min(b.y), grid);
        let notes = voice.doc.notes.iter().enumerate();
        notes
            .filter(|(_, note)| {
                note.out_start <= *frames.end()
                    && note.out_end >= *frames.start()
                    && keys.contains(&voice.doc.target(note))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Ends the running drag as one undo step.
    pub(super) fn finish_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            if let Some(voice) = self.voice.as_mut() {
                voice.commit();
            }
            self.keep(cx);
            cx.notify();
        }
    }

    pub(super) fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE_PIXELS));
        let (mut dx, mut dy) = (f32::from(delta.x), f32::from(delta.y));
        let grid = self.grid.get();
        let zoom = ZOOM_STEP.powf(f64::from(dy / WHEEL_LINE_PIXELS));
        if event.modifiers.secondary(cx) {
            self.zoom_time(zoom, event.position.x);
        } else if event.modifiers.alt {
            let key = self.view.key(event.position.y, grid);
            let row = (self.view.row * zoom as f32).clamp(ROW_HEIGHT_MIN, ROW_HEIGHT_MAX);
            self.view.top = key + (self.view.top - key) * self.view.row / row;
            self.view.row = row;
        } else {
            if event.modifiers.shift && dx == 0.0 {
                std::mem::swap(&mut dx, &mut dy);
            }
            self.view.top += dy / self.view.row;
            let width = f64::from(f32::from(grid.size.width).max(1.0));
            self.view.start -= f64::from(dx) / width * self.view.frames;
        }
        self.clamp_view();
        cx.notify();
    }

    /// Zooms time around `x`; a factor above 1 zooms in.
    fn zoom_time(&mut self, factor: f64, x: Pixels) {
        let grid = self.grid.get();
        let share = f64::from(f32::from(x - grid.left()) / f32::from(grid.size.width).max(1.0));
        let at = self.view.start + share * self.view.frames;
        let min = self.rate() * VIEW_SECONDS_MIN;
        let all = self.out_frames().max(min);
        self.view.frames = (self.view.frames / factor).clamp(min, all);
        self.view.start = at - share * self.view.frames;
    }

    /// Keeps the view on the audio and the keyboard.
    fn clamp_view(&mut self) {
        let last = (self.out_frames() - self.view.frames).max(0.0);
        self.view.start = self.view.start.clamp(0.0, last);
        let rows = f32::from(self.grid.get().size.height) / self.view.row;
        let highest = studio_media::pitch::KEY_MAX + 1.0;
        self.view.top = self.view.top.clamp(rows.min(highest), highest);
    }

    pub(super) fn rate(&self) -> f64 {
        self.voice
            .as_ref()
            .map_or(1.0, |voice| f64::from(voice.doc.track.sample_rate.max(1)))
    }

    pub(super) fn out_frames(&self) -> f64 {
        self.voice
            .as_ref()
            .map_or(1.0, |voice| voice.doc.out_frames().max(1) as f64)
    }
}
