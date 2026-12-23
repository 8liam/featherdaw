//! Pointer routing and local gesture previews.

use gpui::{
    App, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ScrollEvent, Window, px,
};
use studio_core::{
    Clip, ClipId, ClipSource, Edit, EngineCommand, ExpressionKind, Note, NoteId, PatternId,
    PlaylistTrackField, PlaylistTrackId, Snap, SnapRound, Tick,
};
use studio_state::{AppState, EditTool};

use super::{Editor, edits::apply_batch};
use crate::piano_roll::chord::stamp;
use crate::piano_roll::config::LANE_EDIT_LABEL;
use crate::piano_roll::curve_lane;
use crate::piano_roll::velocity_lane;
use crate::playlist::config::GAIN;
use crate::shared::resize::{ResizeEdge, edge_at};
use crate::shared::scrollbar;
use crate::shared::{
    config::*,
    types::{Change, Gesture, Item, Kind, Mode, Preview},
};

mod gesture;

impl Editor {
    /// Makes `pattern` current and opens it in the piano roll or channel
    /// rack, as FL Studio's "Edit patterns in > Automatic" does. `at` is the
    /// pattern tick "Scroll to position" brings into view.
    pub(super) fn edit_pattern(
        pattern: PatternId,
        alternate: bool,
        at: Option<Tick>,
        cx: &mut Context<Self>,
    ) {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |workspace, cx| {
            workspace.edit_pattern_at(pattern, alternate, at, cx);
        });
    }

    /// The pattern tick under `position` inside pattern clip `clip`, wrapped
    /// into the pattern's loop.
    fn pattern_tick(&self, clip: &Clip, position: Point<Pixels>, cx: &App) -> Option<Tick> {
        let ClipSource::Pattern { pattern, offset } = clip.source else {
            return None;
        };
        let project = AppState::global(cx).project.read(cx).project();
        let length =
            crate::shared::types::pattern_length(project.pattern(pattern)?, project.time_signature);
        let inside = self.content_tick(position).0.saturating_sub(clip.start.0);
        Some(Tick((inside + offset.0) % length.0.max(1)))
    }

    fn content_tick(&self, position: Point<Pixels>) -> Tick {
        let grid = self.layout.get().grid();
        self.viewport.at_x(f32::from(position.x - grid.left()))
    }

    pub(super) fn snapped(
        &self,
        position: Point<Pixels>,
        bypass: bool,
        rounding: SnapRound,
    ) -> Tick {
        let snap = if bypass { Snap::None } else { self.snap() };
        self.model
            .meter
            .snap(self.content_tick(position), snap, rounding)
    }

    pub(super) fn row_at(&self, position: Point<Pixels>) -> Option<usize> {
        let y = f32::from(position.y - self.layout.get().grid().top()) + self.viewport.scroll_y;
        self.model.row_at(y)
    }

    fn clamped_row(&self, position: Point<Pixels>) -> usize {
        self.row_at(position).unwrap_or_else(|| {
            if position.y < self.layout.get().grid().top() {
                0
            } else {
                self.model.row_count().saturating_sub(1)
            }
        })
    }

    fn new_item(&self, start: Tick, row: usize, cx: &App) -> Option<Item> {
        let project = AppState::global(cx).project.read(cx).project();
        match self.kind {
            Kind::PianoRoll => {
                project.channel(self.settings.channel?)?;
                project.pattern(self.settings.pattern)?;
                Some(Item::Note(Note {
                    id: NoteId(0),
                    start,
                    length: self.last_length.max(Tick(1)),
                    key: self.piano.place_key(MAX_KEY - row as u8),
                    velocity: VELOCITY_DEFAULT,
                    pan: 0.0,
                    muted: false,
                    expr: self.piano.new_expression(),
                }))
            }
            Kind::Playlist => {
                let (length, source) = self.place_source(cx)?;
                Some(Item::Clip {
                    clip: Clip {
                        id: ClipId(0),
                        track: self.model.track(row)?,
                        start,
                        length,
                        source,
                        muted: false,
                    },
                    row,
                })
            }
        }
    }

    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.properties = None;
        self.preview = Preview::default();
        let layout = self.layout.get();
        let grid = layout.grid();
        let position = event.position;
        if event.button == MouseButton::Middle {
            self.gesture = Some(Gesture {
                button: event.button,
                origin: position,
                last: position,
                mode: Mode::Pan,
            });
            self.redraw(cx);
            return;
        }
        if event.button == MouseButton::Left && self.press_frame(position) {
            self.redraw(cx);
            return;
        }
        if position.y < grid.top()
            && position.x >= grid.left()
            && self.press_ruler(event, window, cx)
        {
            return;
        }
        if event.button == MouseButton::Left && position.y < grid.top() && position.x >= grid.left()
        {
            Self::send(
                EngineCommand::SetPosition(self.snapped(
                    position,
                    event.modifiers.alt,
                    SnapRound::Floor,
                )),
                cx,
            );
            cx.notify();
            return;
        }
        if event.button == MouseButton::Right
            && self.kind == Kind::Playlist
            && position.x < grid.left()
            && position.y >= grid.top()
            && position.y < grid.bottom()
        {
            if let Some(row) = self.row_at(position) {
                if self.on_mute_switch(position) {
                    // FL: right-click on the mute switch solos; Alt solos
                    // the track's group.
                    self.selected_row = row;
                    self.solo_track(row, event.modifiers.alt, cx);
                } else {
                    self.open_track_menu(row, position, window, cx);
                }
            }
            return;
        }
        if event.button == MouseButton::Left
            && position.x < grid.left()
            && position.y >= grid.top()
            && position.y < grid.bottom()
        {
            if let Some(row) = self.row_at(position) {
                if self.kind == Kind::PianoRoll && event.modifiers.secondary(cx) {
                    self.select_key(MAX_KEY - row as u8, event.modifiers.shift);
                } else {
                    self.press_header(row, position, event.modifiers, cx);
                }
            }
            self.redraw(cx);
            return;
        }
        if self.velocity
            && matches!(event.button, MouseButton::Left | MouseButton::Right)
            && velocity_lane::bounds(layout).contains(&position)
            && let Some(param) = self.piano.lane.automation()
        {
            if self.settings.channel.is_some() {
                self.preview.envelope = Some(self.lane_events(param).to_vec());
                self.gesture = Some(Gesture {
                    button: event.button,
                    origin: position,
                    last: position,
                    mode: Mode::Envelope {
                        param,
                        erase: event.button == MouseButton::Right,
                    },
                });
                self.update_gesture(position, event.modifiers, cx);
            }
            self.redraw(cx);
            return;
        }
        if self.velocity
            && matches!(event.button, MouseButton::Left | MouseButton::Right)
            && velocity_lane::bounds(layout).contains(&position)
            && let Some(kind) = self.piano.lane.curve()
        {
            if let Some((note, span)) = self.curve_hit(kind, position) {
                self.gesture = Some(Gesture {
                    button: event.button,
                    origin: position,
                    last: position,
                    mode: Mode::Curve {
                        note,
                        kind,
                        erase: event.button == MouseButton::Right,
                        span,
                    },
                });
                self.update_gesture(position, event.modifiers, cx);
            }
            self.redraw(cx);
            return;
        }
        if self.velocity
            && event.button == MouseButton::Left
            && velocity_lane::bounds(layout).contains(&position)
        {
            if let Some(note) = self.velocity_hit(position) {
                self.gesture = Some(Gesture {
                    button: event.button,
                    origin: position,
                    last: position,
                    mode: Mode::Lane { note },
                });
                self.update_gesture(position, event.modifiers, cx);
            }
            self.redraw(cx);
            return;
        }
        if !grid.contains(&position) {
            cx.notify();
            return;
        }
        let hit = self.model.hit(position, layout, self.viewport);
        if self.kind == Kind::PianoRoll
            && event.button == MouseButton::Right
            && event.click_count >= 2
            && hit.is_none()
            && self.settings.ghosts
            && let Some(channel) = self.model.ghost_hit(position, layout, self.viewport)
        {
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |workspace, cx| {
                workspace.set_selected_channels(smallvec::smallvec![channel], cx)
            });
            return;
        }
        if event.button == MouseButton::Left
            && !event.modifiers.secondary(cx)
            && let Some(item) = &hit
            && self.clip_menu_hit(item, position)
        {
            self.open_clip_menu(item.clone(), position, window, cx);
            return;
        }
        if event.button == MouseButton::Left
            && !event.modifiers.secondary(cx)
            && let Some(item) = &hit
            && let Some(edge) = self.fade_hit(item, position)
        {
            self.selection.clear();
            self.selection.insert(item.id());
            self.gesture = Some(Gesture {
                button: event.button,
                origin: position,
                last: position,
                mode: Mode::Fade {
                    item: item.clone(),
                    edge,
                },
            });
            self.redraw(cx);
            return;
        }
        if event.button == MouseButton::Left
            && !event.modifiers.secondary(cx)
            && let Some(item) = &hit
            && let Item::Clip { clip, row } = *item
            && self.gain_hit(item, position)
        {
            if event.click_count >= 2 {
                let clip = crate::playlist::gain::reset(clip);
                self.replace_changed(GAIN, item.clone(), vec![Item::Clip { clip, row }], cx);
                return;
            }
            self.selection.clear();
            self.selection.insert(item.id());
            self.gesture = Some(Gesture {
                button: event.button,
                origin: position,
                last: position,
                mode: Mode::Gain(item.clone()),
            });
            self.redraw(cx);
            return;
        }
        if event.button == MouseButton::Left
            && event.click_count >= 2
            && let Some(item) = &hit
        {
            // FL: a pattern clip opens its pattern for editing; Alt picks
            // the other editor. An audio clip's title bar opens its
            // channel's settings. Other items open their properties.
            if let Some(channel) = self.title_bar_channel(item, position) {
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |workspace, cx| {
                    workspace.open_channel_settings(channel, cx)
                });
                return;
            }
            match *item {
                Item::Clip {
                    clip:
                        clip @ Clip {
                            source: ClipSource::Pattern { pattern, .. },
                            ..
                        },
                    ..
                } => {
                    let at = self.pattern_tick(&clip, position, cx);
                    Self::edit_pattern(pattern, event.modifiers.alt, at, cx)
                }
                _ => self.open_properties(item.clone(), position, window, cx),
            }
            return;
        }
        let control = event.modifiers.secondary(cx) && event.button == MouseButton::Left;
        let tool = match (event.button, self.settings.tool, self.kind) {
            (MouseButton::Right, _, _) => EditTool::Delete,
            // The piano roll has no slip; the shared tool falls back to Draw.
            (_, EditTool::Slip, Kind::PianoRoll) => EditTool::Draw,
            // Alt+drag slips an audio clip without switching tools. Alt
            // pressed after the drag starts still moves it off the grid.
            (MouseButton::Left, EditTool::Draw, Kind::Playlist)
                if event.modifiers.alt
                    && !event.modifiers.shift
                    && matches!(
                        hit,
                        Some(Item::Clip {
                            clip: Clip {
                                source: ClipSource::Audio { .. },
                                ..
                            },
                            ..
                        })
                    ) =>
            {
                EditTool::Slip
            }
            (_, tool, _) => tool,
        };
        let resize = (event.button == MouseButton::Left)
            .then(|| self.resize_target(position, event.modifiers, cx))
            .flatten();
        let mode = match (control, tool, hit) {
            _ if let Some((item, edge)) = resize => {
                self.grab(&item);
                Mode::Resize {
                    anchor: item,
                    originals: self.selected(),
                    edge,
                }
            }
            (true, _, hit) => Mode::Select {
                base: if event.modifiers.shift {
                    self.selection.clone()
                } else {
                    Default::default()
                },
                hit: hit.map(|item| item.id()),
            },
            (false, EditTool::Select, hit) => Mode::Select {
                base: if event.modifiers.shift {
                    self.selection.clone()
                } else {
                    Default::default()
                },
                hit: hit.map(|item| item.id()),
            },
            (false, EditTool::Delete | EditTool::Mute | EditTool::Paint, _) => Mode::Brush {
                tool,
                visited: Default::default(),
            },
            (false, EditTool::Slice, _) => Mode::Slice,
            (false, EditTool::Slip, Some(item)) => {
                self.selection.clear();
                self.selection.insert(item.id());
                Mode::Slip(item)
            }
            (false, EditTool::Slip, None) => {
                self.selection.clear();
                self.redraw(cx);
                return;
            }
            (false, EditTool::Zoom, _) => Mode::Zoom,
            (false, EditTool::Draw, Some(item)) => {
                self.grab(&item);
                Mode::Move {
                    anchor: item,
                    originals: self.selected(),
                    clone: event.modifiers.shift,
                    new: false,
                }
            }
            (false, EditTool::Draw, None) => {
                let Some(row) = self.row_at(position) else {
                    return;
                };
                let start = self.snapped(position, event.modifiers.alt, SnapRound::Floor);
                let Some(anchor) = self.new_item(start, row, cx) else {
                    return;
                };
                self.selection.clear();
                let originals = match (&anchor, self.piano.chord) {
                    (Item::Note(root), Some(chord)) => {
                        stamp(root, chord).into_iter().map(Item::Note).collect()
                    }
                    _ => vec![anchor.clone()],
                };
                Mode::Move {
                    anchor,
                    originals,
                    clone: false,
                    new: true,
                }
            }
        };
        self.gesture = Some(Gesture {
            button: event.button,
            origin: position,
            last: position,
            mode,
        });
        self.update_gesture(position, event.modifiers, cx);
    }

    /// Starts a drag of the event lane's divider or of the scrollbar.
    /// Returns whether `position` is on either.
    fn press_frame(&mut self, position: Point<Pixels>) -> bool {
        let layout = self.layout.get();
        let mode = if self.on_lane_divider(position) {
            Mode::LaneHeight {
                height: f32::from(layout.velocity),
            }
        } else if self.kind == Kind::PianoRoll && layout.scrollbar().contains(&position) {
            let (track, content) = (layout.scrollbar(), self.model.content_height());
            let Some(thumb) = scrollbar::thumb(track, content, self.viewport.scroll_y) else {
                return true;
            };
            if !thumb.contains(&position) {
                // A press beside the thumb brings it under the pointer.
                let jump = f32::from(position.y - thumb.center().y);
                self.viewport.scroll_y = (self.viewport.scroll_y
                    + scrollbar::scroll_by(track, content, jump))
                .clamp(0.0, self.model.max_scroll(layout));
            }
            Mode::Scroll {
                from: self.viewport.scroll_y,
            }
        } else {
            return false;
        };
        self.gesture = Some(Gesture {
            button: MouseButton::Left,
            origin: position,
            last: position,
            mode,
        });
        true
    }

    fn on_lane_divider(&self, position: Point<Pixels>) -> bool {
        self.layout
            .get()
            .lane_divider()
            .is_some_and(|divider| divider.contains(&position))
    }

    /// Selects `item` for a drag, keeping a selection that already has it.
    fn grab(&mut self, item: &Item) {
        if let Item::Note(note) = item {
            self.last_length = note.length.max(Tick(1));
        }
        if !self.selection.contains(&item.id()) {
            self.selection.clear();
            self.selection.insert(item.id());
        }
        self.extend_groups();
    }

    /// The item edge a left drag from `position` would resize. The clip menu
    /// and fade handles win over it; Shift clones and Ctrl selects instead.
    pub(super) fn resize_target(
        &self,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &App,
    ) -> Option<(Item, ResizeEdge)> {
        let resizes = match self.settings.tool {
            EditTool::Draw | EditTool::Paint => true,
            EditTool::Slip => self.kind == Kind::PianoRoll,
            _ => false,
        };
        if !resizes || modifiers.shift || modifiers.secondary(cx) {
            return None;
        }
        let layout = self.layout.get();
        let item = self.model.hit(position, layout, self.viewport)?;
        if self.clip_menu_hit(&item, position)
            || self.fade_hit(&item, position).is_some()
            || self.gain_hit(&item, position)
        {
            return None;
        }
        let bounds = self.model.item_bounds(&item, layout, self.viewport);
        Some((item, edge_at(bounds, position.x)?))
    }

    /// Whether `position`, beside a playlist track, is on the mute switch at
    /// the right end of the track's chip.
    pub(super) fn on_mute_switch(&self, position: Point<Pixels>) -> bool {
        let chip = self.layout.get().track_chip(px(0.0), px(0.0));
        self.kind == Kind::Playlist
            && (chip.right() - px(TRACK_MUTE_WIDTH)..chip.right()).contains(&position.x)
    }

    /// Ids of track `row`, or of every track in its group with `group`.
    fn header_tracks(
        project: &studio_core::Project,
        row: usize,
        group: bool,
    ) -> Vec<PlaylistTrackId> {
        let rows = if group {
            studio_core::playlist_track_group(project, row)
        } else {
            row..row + 1
        };
        project
            .playlist
            .tracks
            .get(rows)
            .map_or_else(Vec::new, |tracks| {
                tracks.iter().map(|track| track.id).collect()
            })
    }

    /// FL's solo on track `row`, or its whole group: the other unlocked
    /// tracks mute, or all unmute when it is already soloed.
    fn solo_track(&mut self, row: usize, group: bool, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let ids = Self::header_tracks(store.project(), row, group);
            if ids.is_empty() {
                return;
            }
            match studio_core::solo_playlist_tracks(store.project(), &ids) {
                Ok(edits) => {
                    apply_batch(store, SOLO, edits, cx);
                }
                Err(error) => tracing::warn!(%error, "solo failed"),
            }
        });
    }

    fn press_header(
        &mut self,
        row: usize,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let state = AppState::global(cx);
        match self.kind {
            Kind::Playlist => {
                self.selected_row = row;
                if !self.on_mute_switch(position) {
                    return;
                }
                // FL: Ctrl+click solos, Shift+click locks the switch and
                // Alt+click mutes the whole group.
                if modifiers.secondary(cx) {
                    self.solo_track(row, false, cx);
                    return;
                }
                let project = state.project.read(cx).project();
                let Some(track) = project.playlist.tracks.get(row) else {
                    return;
                };
                let (label, edits) = if modifiers.shift {
                    let field = PlaylistTrackField::MuteLocked(!track.mute_locked);
                    (
                        LOCK_MUTE,
                        vec![Edit::SetPlaylistTrack {
                            id: track.id,
                            field,
                        }],
                    )
                } else {
                    let muted = !track.muted;
                    let edits = Self::header_tracks(project, row, modifiers.alt)
                        .into_iter()
                        .map(|id| Edit::SetPlaylistTrack {
                            id,
                            field: PlaylistTrackField::Muted(muted),
                        })
                        .collect();
                    (MUTE, edits)
                };
                let project = state.project.clone();
                project.update(cx, |store, cx| {
                    apply_batch(store, label, edits, cx);
                });
            }
            Kind::PianoRoll => {
                let project = state.project.read(cx).project();
                if let Some(channel) = self
                    .settings
                    .channel
                    .and_then(|id| project.channel_index(id))
                {
                    let (channel, key) = (channel as u32, MAX_KEY - row as u8);
                    self.stop_audition(cx);
                    self.audition = Some((channel, key));
                    Self::send(
                        EngineCommand::NoteOn {
                            channel,
                            key,
                            velocity: VELOCITY_DEFAULT,
                        },
                        cx,
                    );
                }
            }
        }
    }

    /// Selects every note on `key` (FL: Ctrl+click on the keyboard), adding to
    /// the selection with `extend`.
    fn select_key(&mut self, key: u8, extend: bool) {
        if !extend {
            self.selection.clear();
        }
        self.selection.extend(
            self.model
                .items
                .iter()
                .filter(|item| matches!(item, Item::Note(note) if note.key == key))
                .map(|item| item.id()),
        );
    }

    fn velocity_hit(&self, position: Point<Pixels>) -> Option<Note> {
        let lane = velocity_lane::bounds(self.layout.get());
        let x = f32::from(position.x - lane.left());
        let radius = velocity_lane::HIT_WIDTH;
        let first = self.viewport.at_x(x - radius);
        let last = self.viewport.at_x(x + radius);
        let start = self
            .model
            .items
            .partition_point(|item| item.start() < first);
        let end = self
            .model
            .items
            .partition_point(|item| item.start() <= last);
        self.model.items[start..end]
            .iter()
            .filter_map(|item| {
                if let Item::Note(note) = item {
                    Some(note.clone())
                } else {
                    None
                }
            })
            .min_by(|a, b| {
                let score = |note: &Note| {
                    let dx = self.viewport.x(note.start) - x;
                    let bar = velocity_lane::bar(
                        lane,
                        lane.left() + px(self.viewport.x(note.start)),
                        self.piano.lane.value(note),
                    );
                    let dy = f32::from(bar.top() - position.y).max(0.0);
                    dx.hypot(dy)
                };
                score(a).total_cmp(&score(b))
            })
    }

    /// The note whose `kind` curve a press at `position` edits, and the lane's
    /// bend span. Selected notes win over the others.
    fn curve_hit(&self, kind: ExpressionKind, position: Point<Pixels>) -> Option<(Note, f32)> {
        let at = self.content_tick(position);
        let height = velocity_lane::from_position(self.layout.get(), position);
        let span = self.model.bend_span();
        let near = self
            .model
            .spans
            .candidates(&self.model.items, at..at.saturating_add(Tick(1)));
        let near = &self.model.items[near];
        let notes = |selected: bool| {
            near.iter().filter_map(move |item| match item {
                Item::Note(note) if !selected || self.selection.contains(&item.id()) => Some(note),
                _ => None,
            })
        };
        curve_lane::pick(notes(true), kind, at, height, span)
            .or_else(|| curve_lane::pick(notes(false), kind, at, height, span))
            .map(|note| (note.clone(), span))
    }

    pub(super) fn motion(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self
            .gesture
            .as_ref()
            .is_some_and(|gesture| Some(gesture.button) == event.pressed_button)
        {
            self.update_gesture(event.position, event.modifiers, cx);
        } else if self.gesture.is_none() {
            let hover = self
                .resize_target(event.position, event.modifiers, cx)
                .is_some();
            let divider = self.on_lane_divider(event.position);
            if (self.resize_hover, self.divider_hover) != (hover, divider) {
                (self.resize_hover, self.divider_hover) = (hover, divider);
                cx.notify();
            }
        }
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(WHEEL_LINE));
        let layout = self.layout.get();
        let x = f32::from(event.position.x - layout.grid().left());
        let y = f32::from(delta.y);
        if event.modifiers.secondary(cx) {
            self.viewport.zoom_at(
                x,
                self.viewport.scale * (y * WHEEL_ZOOM_GAIN as f32).exp() as f64,
            );
        } else if self.kind == Kind::PianoRoll
            && event.modifiers.alt
            && let Some(Item::Note(note)) = self.model.hit(event.position, layout, self.viewport)
        {
            let target = self.piano.lane;
            let updated = target.with_value(
                note.clone(),
                target.value(&note) + y.signum() * VELOCITY_WHEEL,
            );
            if updated != note {
                self.apply_items(
                    LANE_EDIT_LABEL,
                    vec![(Change::Replace, vec![Item::Note(updated)])],
                    cx,
                );
            }
        } else {
            let h = f32::from(delta.x);
            let (horizontal, vertical) = if event.modifiers.shift && h == 0.0 {
                (y, 0.0)
            } else {
                (h, y)
            };
            self.viewport
                .pan(-horizontal, -vertical, self.model.max_scroll(layout));
        }
        self.redraw(cx);
    }
}
