//! Gesture previews and mouse-up edit batches.

use gpui::{App, Context, Modifiers, MouseButton, MouseUpEvent, Pixels, Point, px};
use studio_core::{Snap, SnapRound, Tick, time::frames_per_tick};
use studio_state::{AppState, EditTool};

use crate::piano_roll::config::LANE_EDIT_LABEL;
use crate::piano_roll::curve_lane;
use crate::piano_roll::velocity_lane;
use crate::piano_roll::view::PianoView;
use crate::shared::{
    config::*,
    resize::{ContentScale, ResizeEdge, resized},
    scrollbar,
    snap::cell_size,
    tools::{rectangle, split},
    types::{Change, Item, Kind, Mode, Preview, pattern_length},
};

use super::Editor;

const MAX_BRUSH_SAMPLES: usize = 256;

impl Editor {
    pub(in crate::shared) fn update_gesture(
        &mut self,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let layout = self.layout.get();
        let delta = position - gesture.last;
        let origin = gesture.origin;
        match &mut gesture.mode {
            Mode::Pan => self.viewport.pan(
                -f32::from(delta.x),
                -f32::from(delta.y),
                self.model.max_scroll(layout),
            ),
            Mode::Move {
                anchor,
                originals,
                clone,
                new,
            } => {
                let from = self.content_tick(origin);
                let to = self.content_tick(position);
                let offset = i128::from(to.0) - i128::from(from.0);
                let raw = Tick(
                    (i128::from(anchor.start().0) + offset).clamp(0, i128::from(u64::MAX)) as u64,
                );
                let target = if modifiers.alt || position.x == origin.x {
                    raw
                } else {
                    self.model.meter.snap(raw, self.snap(), SnapRound::Nearest)
                };
                let rows = self.clamped_row(position) as i64 - self.clamped_row(origin) as i64;
                self.preview.items = self.translated(
                    originals,
                    i128::from(target.0) - i128::from(anchor.start().0),
                    rows,
                );
                if self.kind == Kind::PianoRoll && *new {
                    self.preview.items = shift_to_scale(&self.preview.items, self.piano);
                } else if self.kind == Kind::PianoRoll && rows != 0 {
                    let piano = self.piano;
                    for item in &mut self.preview.items {
                        if let Item::Note(note) = item {
                            note.key = piano.place_key(note.key);
                        }
                    }
                }
                // The originals never change during a drag, so they are hidden once.
                if !*clone && !*new && self.preview.hidden.is_empty() {
                    self.preview.hidden = originals.iter().map(|item| item.id()).collect();
                }
            }
            Mode::Resize {
                anchor,
                originals,
                edge,
            } => {
                let delta = if position.x == origin.x {
                    0
                } else {
                    let offset = i128::from(self.content_tick(position).0)
                        - i128::from(self.content_tick(origin).0);
                    self.edge_delta(anchor, *edge, offset, modifiers.alt)
                };
                self.preview.items = self.resized(originals, *edge, delta, modifiers.alt, cx);
                // The originals never change during a drag, so they are hidden once.
                if self.preview.hidden.is_empty() {
                    self.preview.hidden = originals.iter().map(|item| item.id()).collect();
                }
            }
            Mode::Brush { tool, visited } => {
                let distance = f32::from(delta.x.abs().max(delta.y.abs()));
                let step = match tool {
                    EditTool::Paint => (self.viewport.scale
                        * crate::shared::snap::cell_size(self.snap(), self.model.signature).0
                            as f64)
                        .max(1.0) as f32,
                    _ => BRUSH_STEP,
                };
                let samples = ((distance / step).ceil() as usize).clamp(1, MAX_BRUSH_SAMPLES);
                for i in 1..=samples {
                    let at = gesture.last + delta * (i as f32 / samples as f32);
                    self.brush(*tool, visited, at, modifiers.alt, cx);
                }
            }
            Mode::Select { base, hit } => {
                self.selection.clone_from(base);
                if moved(origin, position) {
                    let area = rectangle(origin, position).intersect(&layout.grid());
                    let ticks = self.content_tick(area.origin)
                        ..self
                            .content_tick(area.bottom_right())
                            .saturating_add(Tick(1));
                    let candidates = self.model.spans.candidates(&self.model.items, ticks);
                    self.selection.extend(
                        self.model.items[candidates]
                            .iter()
                            .filter(|item| {
                                self.model
                                    .item_bounds(item, layout, self.viewport)
                                    .intersects(&area)
                            })
                            .map(|item| item.id()),
                    );
                    self.preview.rectangle = Some(area);
                } else {
                    self.selection.extend(*hit);
                    self.preview.rectangle = None;
                }
                self.extend_groups();
            }
            Mode::Slice => {
                let at = self.snapped(position, modifiers.alt, SnapRound::Nearest);
                self.preview.slice_x = Some(layout.grid().left() + px(self.viewport.x(at)));
            }
            Mode::Zoom => self.preview.rectangle = Some(rectangle(origin, position)),
            Mode::Envelope { erase, .. } => self.draw_envelope(position, *erase, modifiers.alt),
            Mode::Lane { note } => {
                let value = velocity_lane::from_position(layout, position);
                self.preview.items =
                    vec![Item::Note(self.piano.lane.with_value(note.clone(), value))];
                self.preview.hidden.insert(note.id.0);
            }
            Mode::Curve {
                note,
                kind,
                erase,
                span,
            } => {
                let mut edited = match self.preview.items.pop() {
                    Some(Item::Note(edited)) => edited,
                    _ => note.clone(),
                };
                if *erase {
                    let reach = px(velocity_lane::HIT_WIDTH);
                    let mut from = position.min(&gesture.last);
                    let mut to = position.max(&gesture.last);
                    from.x -= reach;
                    to.x += reach;
                    curve_lane::erase(
                        &mut edited,
                        *kind,
                        self.content_tick(from),
                        self.content_tick(to),
                    );
                } else {
                    let at = self.snapped(position, modifiers.alt, SnapRound::Nearest);
                    let height = velocity_lane::from_position(layout, position);
                    let value = curve_lane::value(*kind, height, *span);
                    curve_lane::draw(&mut edited, *kind, at, value);
                }
                self.preview.items = vec![Item::Note(edited)];
                self.preview.hidden.insert(note.id.0);
            }
            Mode::RulerSelect { anchor } => {
                self.preview.loop_region = self.ruler_selection(*anchor, position, modifiers.alt);
            }
            Mode::LaneHeight { height } => {
                let limit = f32::from(layout.lane_limit());
                self.lane_height = (*height + f32::from(origin.y - position.y))
                    .min(limit)
                    .max(VELOCITY_LANE_MIN);
            }
            Mode::Scroll { from } => {
                let moved = scrollbar::scroll_by(
                    layout.scrollbar(),
                    self.model.content_height(),
                    f32::from(position.y - origin.y),
                );
                self.viewport.scroll_y = (*from + moved).clamp(0.0, self.model.max_scroll(layout));
            }
            Mode::Slip(item) => {
                self.preview.items = vec![self.slipped(item, origin, position, cx)];
                self.preview.hidden.insert(item.id());
            }
            Mode::Fade { item, edge } => {
                if let Item::Clip { clip, row } = *item {
                    let delta = i128::from(self.content_tick(position).0)
                        - i128::from(self.content_tick(origin).0);
                    let clip = crate::playlist::fades::dragged(clip, *edge, delta);
                    self.preview.items = vec![Item::Clip { clip, row }];
                    self.preview.hidden.insert(item.id());
                }
            }
            Mode::Gain(item) => {
                if let Item::Clip { clip, row } = *item {
                    let up = f32::from(origin.y - position.y);
                    let clip = crate::playlist::gain::dragged(clip, up);
                    self.preview.items = vec![Item::Clip { clip, row }];
                    self.preview.hidden.insert(item.id());
                }
            }
        }
        gesture.last = position;
        self.gesture = Some(gesture);
        self.redraw(cx);
    }

    /// Ticks `anchor`'s edge moves for a pointer offset of `offset` ticks,
    /// landing on the grid unless `bypass`.
    fn edge_delta(&self, anchor: &Item, edge: ResizeEdge, offset: i128, bypass: bool) -> i128 {
        let from = match edge {
            ResizeEdge::Start => anchor.start(),
            ResizeEdge::End => anchor.end(),
        };
        let raw = Tick((i128::from(from.0) + offset).clamp(0, i128::from(u64::MAX)) as u64);
        let to = self
            .model
            .meter
            .snap(raw, self.resize_snap(bypass), SnapRound::Nearest);
        i128::from(to.0) - i128::from(from.0)
    }

    fn resize_snap(&self, bypass: bool) -> Snap {
        if bypass { Snap::None } else { self.snap() }
    }

    /// `items` with `edge` moved by `delta` ticks, at least one grid cell long.
    fn resized(
        &self,
        items: &[Item],
        edge: ResizeEdge,
        delta: i128,
        bypass: bool,
        cx: &App,
    ) -> Vec<Item> {
        if delta == 0 {
            return items.to_vec();
        }
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        let scale = ContentScale {
            frames_per_tick: frames_per_tick(state.engine.read(cx).sample_rate(), project.tempo),
            tempo: project.tempo,
            pattern_length: |id| {
                project.pattern(id).map_or(Tick(1), |pattern| {
                    pattern_length(pattern, project.time_signature)
                })
            },
        };
        let min = cell_size(self.resize_snap(bypass), self.model.signature);
        items
            .iter()
            .map(|item| resized(item.clone(), edge, delta, min, &scale))
            .collect()
    }

    fn brush(
        &mut self,
        tool: EditTool,
        visited: &mut crate::shared::selection::Selection,
        position: Point<Pixels>,
        bypass: bool,
        cx: &App,
    ) {
        let layout = self.layout.get();
        if !layout.grid().contains(&position) {
            return;
        }
        let hit = self.model.hit(position, layout, self.viewport);
        if tool == EditTool::Paint {
            let Some(row) = self.row_at(position) else {
                return;
            };
            let start = self.snapped(position, bypass, SnapRound::Floor);
            let Some(item) = self.new_item(start, row, cx) else {
                return;
            };
            let candidates = self
                .model
                .spans
                .candidates(&self.model.items, start..item.end());
            let overlaps = |existing: &Item| {
                existing.row() == item.row()
                    && existing.end() > start
                    && existing.start() < item.end()
            };
            if !self.model.items[candidates].iter().any(overlaps)
                && !self.preview.items.iter().any(overlaps)
            {
                self.preview.items.push(item);
            }
        } else if let Some(item) = hit
            && visited.insert(item.id())
        {
            self.preview.hidden.insert(item.id());
            if tool == EditTool::Mute {
                let muted = item.muted();
                self.preview.items.push(item.with_mute(!muted));
            }
        }
    }

    pub(in crate::shared::types::editor) fn release(
        &mut self,
        event: &MouseUpEvent,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left {
            self.stop_audition(cx);
        }
        if self
            .gesture
            .as_ref()
            .is_none_or(|gesture| event.button != gesture.button)
        {
            return;
        }
        self.update_gesture(event.position, event.modifiers, cx);
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let Preview {
            items,
            hidden,
            loop_region,
            envelope,
            ..
        } = std::mem::take(&mut self.preview);
        match gesture.mode {
            Mode::Pan | Mode::Select { .. } | Mode::LaneHeight { .. } | Mode::Scroll { .. } => {}
            Mode::Move {
                originals,
                clone,
                new,
                ..
            } => {
                let (label, change, items) = if new {
                    (self.draw_label(), Change::Add, items)
                } else if clone {
                    let items = if moved(gesture.origin, event.position) {
                        items
                    } else {
                        Vec::new()
                    };
                    (CLONE, Change::Add, items)
                } else {
                    let changed = items
                        .into_iter()
                        .zip(originals)
                        .filter_map(|(item, old)| (item != old).then_some(item))
                        .collect();
                    (MOVE, Change::Replace, changed)
                };
                self.apply_items(label, vec![(change, items)], cx);
            }
            Mode::Resize {
                anchor, originals, ..
            } => {
                if let Some(Item::Note(note)) = items.iter().find(|item| item.id() == anchor.id()) {
                    self.last_length = note.length;
                }
                let changed = items
                    .into_iter()
                    .zip(originals)
                    .filter_map(|(item, old)| (item != old).then_some(item))
                    .collect();
                self.apply_items(RESIZE, vec![(Change::Replace, changed)], cx);
            }
            Mode::Brush { tool, .. } => {
                let (label, change, items) = match tool {
                    EditTool::Paint => (self.draw_label(), Change::Add, items),
                    EditTool::Mute => (MUTE, Change::Replace, items),
                    _ => (
                        DELETE,
                        Change::Remove,
                        self.model
                            .items
                            .iter()
                            .filter(|item| hidden.contains(&item.id()))
                            .cloned()
                            .collect(),
                    ),
                };
                self.apply_items(label, vec![(change, items)], cx);
            }
            Mode::Slice => self.slice(gesture.origin, event.position, event.modifiers.alt, cx),
            Mode::Zoom => {
                let layout = self.layout.get();
                if moved(gesture.origin, event.position) {
                    self.viewport.fit(
                        self.content_tick(rectangle(gesture.origin, event.position).origin),
                        self.content_tick(rectangle(gesture.origin, event.position).bottom_right()),
                        layout.width(),
                    );
                } else {
                    let x = f32::from(event.position.x - layout.grid().left());
                    let factor = if event.modifiers.alt {
                        1.0 / ZOOM_FACTOR
                    } else {
                        ZOOM_FACTOR
                    };
                    self.viewport.zoom_at(x, self.viewport.scale * factor);
                }
            }
            Mode::Envelope { param, .. } => {
                self.commit_envelope(param, envelope.unwrap_or_default(), cx);
            }
            Mode::Lane { note } | Mode::Curve { note, .. } => {
                let items = items
                    .into_iter()
                    .filter(|item| *item != Item::Note(note.clone()))
                    .collect();
                self.apply_items(LANE_EDIT_LABEL, vec![(Change::Replace, items)], cx);
            }
            Mode::RulerSelect { .. } => self.set_loop_region(loop_region, cx),
            Mode::Slip(original) => {
                self.replace_changed(crate::playlist::config::SLIP, original, items, cx);
            }
            Mode::Fade { item: original, .. } => {
                self.replace_changed(crate::playlist::config::FADE, original, items, cx);
            }
            Mode::Gain(original) => {
                self.replace_changed(crate::playlist::config::GAIN, original, items, cx);
            }
        }
        self.redraw(cx);
    }

    /// Replaces the items that differ from `original` as one undo step.
    pub(super) fn replace_changed(
        &mut self,
        label: &'static str,
        original: Item,
        items: Vec<Item>,
        cx: &mut Context<Self>,
    ) {
        let items: Vec<_> = items.into_iter().filter(|item| *item != original).collect();
        self.apply_items(label, vec![(Change::Replace, items)], cx);
    }

    fn draw_label(&self) -> &'static str {
        if self.kind == Kind::PianoRoll {
            ADD_NOTES
        } else {
            ADD_CLIPS
        }
    }

    fn slice(
        &mut self,
        origin: Point<Pixels>,
        position: Point<Pixels>,
        bypass: bool,
        cx: &mut Context<Self>,
    ) {
        let at = self.snapped(position, bypass, SnapRound::Nearest);
        let rows = [self.clamped_row(origin), self.clamped_row(position)];
        let bounds = rows[0].min(rows[1])..=rows[0].max(rows[1]);
        let state = AppState::global(cx);
        let tempo = state.project.read(cx).project().tempo;
        let frame_scale = frames_per_tick(state.engine.read(cx).sample_rate(), tempo);
        let items = &self.model.items;
        let candidates = self
            .model
            .spans
            .candidates(items, at..at.saturating_add(Tick(1)));
        let (left, right) = items[candidates]
            .iter()
            .filter(|item| bounds.contains(&item.row()))
            .filter_map(|item| split(item.clone(), at, frame_scale, tempo))
            .unzip();
        self.apply_items(
            SLICE,
            vec![(Change::Replace, left), (Change::Add, right)],
            cx,
        );
    }
}

/// Snaps the first note (a chord root) to the scale and shifts the rest by the
/// same amount, so a stamped chord keeps its shape. Tones outside the key range drop.
fn shift_to_scale(items: &[Item], piano: PianoView) -> Vec<Item> {
    let Some(Item::Note(root)) = items.first() else {
        return items.to_vec();
    };
    let shift = i16::from(piano.place_key(root.key)) - i16::from(root.key);
    items
        .iter()
        .filter_map(|item| match item.clone() {
            Item::Note(mut note) => {
                let key = i16::from(note.key) + shift;
                note.key = u8::try_from(key).ok().filter(|key| *key <= MAX_KEY)?;
                Some(Item::Note(note))
            }
            clip => Some(clip),
        })
        .collect()
}

fn moved(origin: Point<Pixels>, position: Point<Pixels>) -> bool {
    let delta = position - origin;
    delta.x.abs().max(delta.y.abs()) >= px(DRAG_THRESHOLD)
}
