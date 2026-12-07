//! Timeline model, row geometry and hit testing.

use std::collections::HashMap;
use std::ops::Range;

use gpui::{App, Bounds, Pixels, Point, point, px, size};
use studio_core::config::DEFAULT_PATTERN_STEPS;
use studio_core::time::{ticks_per_bar, ticks_per_step};
use studio_core::{Pattern, PatternLength, PlaylistTrackId, Tick, TimeSignature, TrackHeight};
use studio_state::AppState;
use studio_ui::theme;

use super::{Item, Kind, Layout, Model, Settings};
use crate::shared::{config::*, selection::Spans, viewport::Viewport};

impl Settings {
    pub(super) fn read(cx: &App) -> Self {
        let workspace = AppState::global(cx).workspace.read(cx);
        Self {
            pattern: workspace.current_pattern,
            channel: workspace.selected_channels.first().copied(),
            snap: workspace.snap,
            tool: workspace.tool,
            typing_piano: workspace.typing_piano,
        }
    }
}

pub(crate) fn pattern_length(pattern: &Pattern, signature: TimeSignature) -> Tick {
    let step = ticks_per_step().0;
    match pattern.length {
        PatternLength::Steps(steps) => Tick((u64::from(steps) * step).max(1)),
        PatternLength::Auto => {
            let end = pattern
                .lanes
                .iter()
                .flat_map(|lane| &lane.notes)
                .map(|note| note.start.saturating_add(note.length).0)
                .max()
                .unwrap_or(0);
            let bar = ticks_per_bar(signature).0;
            let minimum = u64::from(DEFAULT_PATTERN_STEPS) * step;
            Tick(end.div_ceil(bar).saturating_mul(bar).max(minimum))
        }
    }
}

impl Model {
    pub(super) fn read(kind: Kind, settings: Settings, cx: &App) -> Self {
        let project = AppState::global(cx).project.read(cx).project();
        let sizes = theme(cx).sizes;
        let mut rows = vec![0.0];
        let mut tracks = Vec::new();
        let mut pattern_end = Tick::ZERO;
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
                        settings
                            .channel
                            .and_then(|channel| pattern.lane(channel))
                            .map_or_else(Vec::new, |lane| {
                                lane.notes.iter().copied().map(Item::Note).collect()
                            })
                    })
            }
        };
        let spans = Spans::new(&items);
        Self {
            items,
            spans,
            rows,
            tracks,
            signature: project.time_signature,
            pattern_end,
        }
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

    pub(super) fn max_scroll(&self, layout: Layout) -> f32 {
        (self.rows.last().copied().unwrap_or(0.0) - f32::from(layout.grid().size.height)).max(0.0)
    }

    pub(super) fn row_top(&self, row: usize, view: Viewport, grid: Bounds<Pixels>) -> Pixels {
        grid.origin.y + px(self.rows[row] - view.scroll_y)
    }

    pub(super) fn row_height(&self, row: usize) -> Pixels {
        px(self.rows[row + 1] - self.rows[row])
    }

    pub(super) fn item_bounds(&self, item: Item, layout: Layout, view: Viewport) -> Bounds<Pixels> {
        let grid = layout.grid();
        let y = self.row_top(item.row(), view, grid);
        let width = (view.x(item.end()) - view.x(item.start())).max(ITEM_MIN_WIDTH);
        Bounds::new(
            point(
                grid.origin.x + px(view.x(item.start())),
                y + px(ITEM_PADDING),
            ),
            size(
                px(width),
                (self.row_height(item.row()) - px(ITEM_PADDING * 2.0)).max(px(LINE)),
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
            .copied()
            .find(|item| self.item_bounds(*item, layout, view).contains(&position))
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
            velocity: px(0.0),
        };
        let view = Viewport {
            left: 8.0,
            scale: 1.0,
            scroll_y: 14.0,
        };
        assert_eq!(
            model
                .hit(point(px(85.0), px(31.0)), layout, view)
                .map(Item::id),
            Some(2)
        );
        assert_eq!(
            model
                .hit(point(px(103.0), px(31.0)), layout, view)
                .map(Item::id),
            Some(1)
        );
        assert_eq!(model.hit(point(px(85.0), px(20.0)), layout, view), None);
    }

    #[test]
    fn fixed_length_overrides_note_extent() {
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
