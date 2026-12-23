//! Timeline model, row geometry and hit testing.

use std::collections::HashMap;
use std::ops::Range;

use gpui::{App, Bounds, Pixels, Point, point, px, size};
use studio_core::rack::{channel_loop, loop_starts};
use studio_core::{
    AutomationTarget, ChannelId, Note, Pattern, PatternId, PlaylistTrackId, Project, TempoMap,
    Tick, TimeSignature, TrackHeight,
};
use studio_state::AppState;
use studio_ui::theme;

use super::{Item, Kind, LaneEnvelope, Layout, Model, Settings};
use crate::shared::{config::*, meter::Meter, selection::Spans, viewport::Viewport};

impl Settings {
    pub(super) fn read(cx: &App) -> Self {
        let workspace = AppState::global(cx).workspace.read(cx);
        Self {
            pattern: workspace.current_pattern,
            channel: workspace.selected_channels.first().copied(),
            snap: workspace.snap,
            tool: workspace.tool,
            typing_piano: workspace.typing_piano,
            ghosts: workspace.ghost_notes.show,
            ghost_revision: workspace.ghost_notes.revision,
        }
    }
}

pub(crate) fn pattern_length(pattern: &Pattern, signature: TimeSignature) -> Tick {
    pattern.length_ticks(signature)
}

/// The first envelope of `pattern` for each setting of `channel`.
fn lane_envelopes(project: &Project, pattern: PatternId, channel: ChannelId) -> Vec<LaneEnvelope> {
    let mut envelopes: Vec<LaneEnvelope> = Vec::new();
    for automation in &project.automation {
        let AutomationTarget::Channel {
            channel: owner,
            param,
        } = automation.target
        else {
            continue;
        };
        if automation.pattern == Some(pattern)
            && owner == channel
            && envelopes.iter().all(|envelope| envelope.param != param)
        {
            envelopes.push(LaneEnvelope {
                id: automation.id,
                param,
                points: automation.points.clone(),
            });
        }
    }
    envelopes
}

/// The passes after the first of a lane that loops at `every`. They keep the
/// ids of their notes.
fn repeats(items: &[Item], every: Option<Tick>, length: Tick) -> Vec<Item> {
    if every.is_none() {
        return Vec::new();
    }
    let mut repeats: Vec<Item> = items
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) if !note.muted => Some(note),
            _ => None,
        })
        .flat_map(|note| {
            loop_starts(note.start, every, length)
                .skip(1)
                .map(move |start| {
                    Item::Note(Note {
                        start,
                        ..note.clone()
                    })
                })
        })
        .collect();
    repeats.sort_by_key(|item| item.start());
    repeats
}

impl Model {
    pub(super) fn read(kind: Kind, settings: Settings, cx: &App) -> Self {
        let state = AppState::global(cx);
        let ghost_notes = &state.workspace.read(cx).ghost_notes;
        let store = state.project.read(cx);
        let project = store.project();
        let tempo = match kind {
            Kind::Playlist => store.tempo_map(),
            Kind::PianoRoll => TempoMap::default(),
        };
        let sizes = theme(cx).sizes;
        let mut rows = vec![0.0];
        let mut tracks = Vec::new();
        let mut track_names = Vec::new();
        let mut pattern_end = Tick::ZERO;
        let mut ghosts = Vec::new();
        let lane_loop = Self::lane_loop(kind, settings, project);
        let mut ghost_channels = HashMap::new();
        let items: Vec<Item> = match kind {
            Kind::Playlist => {
                let mut y = 0.0;
                let track_rows: HashMap<_, _> = project
                    .playlist
                    .tracks
                    .iter()
                    .enumerate()
                    .map(|(row, track)| {
                        y += f32::from(match track.height {
                            TrackHeight::Small => sizes.track_height_small,
                            TrackHeight::Normal => sizes.track_height_normal,
                            TrackHeight::Large => sizes.track_height_large,
                        });
                        rows.push(y);
                        tracks.push(track.id);
                        track_names.push(track.name.clone().into());
                        (track.id, row)
                    })
                    .collect();
                project
                    .playlist
                    .clips
                    .iter()
                    .filter_map(|clip| {
                        let row = *track_rows.get(&clip.track)?;
                        Some(Item::Clip { clip: *clip, row })
                    })
                    .collect()
            }
            Kind::PianoRoll => {
                rows.extend(
                    (1..=usize::from(MAX_KEY) + 1).map(|row| row as f32 * PIANO_ROW_HEIGHT),
                );
                project
                    .pattern(settings.pattern)
                    .map_or_else(Vec::new, |pattern| {
                        pattern_end = pattern_length(pattern, project.time_signature);
                        for lane in pattern
                            .lanes
                            .iter()
                            .filter(|lane| Some(lane.channel) != settings.channel)
                            .filter(|lane| !ghost_notes.hidden.contains(&lane.channel))
                        {
                            for note in &lane.notes {
                                ghost_channels.insert(note.id.0, lane.channel);
                                ghosts.push(Item::Note(note.clone()));
                            }
                        }
                        ghosts.sort_by_key(|item| item.start());
                        settings
                            .channel
                            .and_then(|channel| pattern.lane(channel))
                            .map_or_else(Vec::new, |lane| {
                                lane.notes.iter().cloned().map(Item::Note).collect()
                            })
                    })
            }
        };
        let envelopes = match (kind, settings.channel) {
            (Kind::PianoRoll, Some(channel)) => lane_envelopes(project, settings.pattern, channel),
            _ => Vec::new(),
        };
        let spans = Spans::new(&items);
        let ghost_spans = Spans::new(&ghosts);
        let repeats = repeats(&items, lane_loop, pattern_end);
        let repeat_spans = Spans::new(&repeats);
        Self {
            items,
            spans,
            repeats,
            repeat_spans,
            lane_loop,
            ghosts,
            ghost_spans,
            ghost_channels,
            rows,
            tracks,
            track_names,
            signature: project.time_signature,
            meter: match kind {
                Kind::Playlist => Meter::new(project.time_signature, &project.playlist.markers),
                Kind::PianoRoll => Meter::constant(project.time_signature),
            },
            tempo,
            pattern_end,
            envelopes,
        }
    }

    /// How often the piano roll channel's lane repeats in the pattern.
    pub(super) fn lane_loop(kind: Kind, settings: Settings, project: &Project) -> Option<Tick> {
        if kind != Kind::PianoRoll {
            return None;
        }
        let pattern = project.pattern(settings.pattern)?;
        let channel = project.channel(settings.channel?)?;
        channel_loop(channel, pattern_length(pattern, project.time_signature))
    }

    pub(super) fn row_count(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }

    pub(super) fn row_at(&self, y: f32) -> Option<usize> {
        if y < 0.0 {
            return None;
        }
        let row = self
            .rows
            .partition_point(|edge| *edge <= y)
            .saturating_sub(1);
        (row < self.row_count()).then_some(row)
    }

    pub(super) fn visible_rows(&self, view: Viewport, height: f32) -> Range<usize> {
        let start = self
            .rows
            .partition_point(|y| *y <= view.scroll_y)
            .saturating_sub(1);
        let end = self.rows.partition_point(|y| *y < view.scroll_y + height);
        start.min(self.row_count())..end.min(self.row_count())
    }

    /// Height of all rows.
    pub(super) fn content_height(&self) -> f32 {
        self.rows.last().copied().unwrap_or(0.0)
    }

    pub(super) fn max_scroll(&self, layout: Layout) -> f32 {
        (self.content_height() - f32::from(layout.grid().size.height)).max(0.0)
    }

    pub(super) fn row_top(&self, row: usize, view: Viewport, grid: Bounds<Pixels>) -> Pixels {
        grid.origin.y + px(self.rows[row] - view.scroll_y)
    }

    /// Semitones the bend curve lane spans up and down.
    pub(super) fn bend_span(&self) -> f32 {
        crate::piano_roll::curve_lane::bend_span(self.items.iter().filter_map(|item| match item {
            Item::Note(note) => Some(note),
            Item::Clip { .. } => None,
        }))
    }

    pub(super) fn row_height(&self, row: usize) -> Pixels {
        px(self.rows[row + 1] - self.rows[row])
    }

    pub(super) fn item_bounds(
        &self,
        item: &Item,
        layout: Layout,
        view: Viewport,
    ) -> Bounds<Pixels> {
        let grid = layout.grid();
        let y = self.row_top(item.row(), view, grid);
        let width = (view.x(item.end()) - view.x(item.start())).max(ITEM_MIN_WIDTH);
        // A clip lines up with its track's chip. A note keeps clear of the
        // line at the bottom of its row and of the one above.
        let (above, below) = match item {
            Item::Clip { .. } => (0.0, TRACK_GAP),
            Item::Note(_) => (NOTE_ROW_GAP, NOTE_ROW_GAP + LINE),
        };
        Bounds::new(
            point(grid.origin.x + px(view.x(item.start())), y + px(above)),
            size(
                px(width),
                (self.row_height(item.row()) - px(above + below)).max(px(LINE)),
            ),
        )
    }

    pub(super) fn hit(
        &self,
        position: Point<Pixels>,
        layout: Layout,
        view: Viewport,
    ) -> Option<Item> {
        let grid = layout.grid();
        if !grid.contains(&position) {
            return None;
        }
        let x = f32::from(position.x - grid.origin.x);
        let range =
            view.at_x(x - ITEM_MIN_WIDTH)..view.at_x(x + ITEM_MIN_WIDTH).saturating_add(Tick(1));
        self.items[self.spans.candidates(&self.items, range)]
            .iter()
            .rev()
            .find(|item| self.item_bounds(item, layout, view).contains(&position))
            .cloned()
    }

    /// Channel of the ghost note under `position`.
    pub(super) fn ghost_hit(
        &self,
        position: Point<Pixels>,
        layout: Layout,
        view: Viewport,
    ) -> Option<ChannelId> {
        let grid = layout.grid();
        if !grid.contains(&position) {
            return None;
        }
        let x = f32::from(position.x - grid.origin.x);
        let range =
            view.at_x(x - ITEM_MIN_WIDTH)..view.at_x(x + ITEM_MIN_WIDTH).saturating_add(Tick(1));
        self.ghosts[self.ghost_spans.candidates(&self.ghosts, range)]
            .iter()
            .rev()
            .find(|item| self.item_bounds(item, layout, view).contains(&position))
            .and_then(|item| self.ghost_channels.get(&item.id()).copied())
    }

    pub(super) fn track(&self, row: usize) -> Option<PlaylistTrackId> {
        self.tracks.get(row).copied()
    }

    pub(super) fn move_row(&self, item: Item, row: usize) -> Option<Item> {
        match item {
            Item::Note(mut note) if row <= usize::from(MAX_KEY) => {
                note.key = MAX_KEY - row as u8;
                Some(Item::Note(note))
            }
            Item::Clip { mut clip, .. } => {
                clip.track = self.track(row)?;
                Some(Item::Clip { clip, row })
            }
            Item::Note(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Note, NoteId, PatternField};

    #[test]
    fn hit_tests_overlaps_and_uses_visible_row_after_scrolling() {
        let note = |id, start, length| {
            Item::Note(Note {
                id: NoteId(id),
                start: Tick(start),
                length: Tick(length),
                key: MAX_KEY - 1,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            })
        };
        let items = vec![note(1, 4, 40), note(2, 20, 8)];
        let model = Model {
            spans: Spans::new(&items),
            items,
            rows: vec![0.0, 14.0, 28.0],
            ..Model::default()
        };
        let layout = Layout {
            bounds: Bounds::new(point(px(50.0), px(10.0)), size(px(100.0), px(100.0))),
            header: px(20.0),
            ruler: px(15.0),
            ..Layout::default()
        };
        let view = Viewport {
            left: 8.0,
            scale: 1.0,
            scroll_y: 14.0,
        };
        assert_eq!(
            model
                .hit(point(px(85.0), px(31.0)), layout, view)
                .map(|item| item.id()),
            Some(2)
        );
        assert_eq!(
            model
                .hit(point(px(103.0), px(31.0)), layout, view)
                .map(|item| item.id()),
            Some(1)
        );
        assert_eq!(model.hit(point(px(85.0), px(20.0)), layout, view), None);
    }

    #[test]
    fn fixed_length_overrides_note_extent() {
        use studio_core::PatternLength;

        let mut project = studio_core::Project::new_default();
        let id = project.patterns[0].id;
        let edit = studio_core::Edit::SetPattern {
            id,
            field: PatternField::Length(PatternLength::Steps(3)),
        };
        studio_core::apply(&mut project, edit).unwrap();
        assert_eq!(
            pattern_length(&project.patterns[0], project.time_signature),
            Tick(72)
        );
    }
}
