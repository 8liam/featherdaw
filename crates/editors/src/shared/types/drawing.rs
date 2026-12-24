//! Timeline painting and text pass.

use gpui::{
    App, Bounds, ContentMask, Hsla, PathBuilder, Pixels, SharedString, TextAlign, TextRun, Window,
    fill, point, px, size,
};
use studio_core::Tick;
use studio_core::time::{frames_per_tick, ticks_per_bar};
use studio_state::AppState;
use studio_ui::{Theme, theme};

use super::{Editor, Item, Kind, Layout};
use crate::piano_roll::config::{GHOST_ALPHA, NOTE_LABEL_MIN_WIDTH, REPEAT_ALPHA};
use crate::playlist::gain as playlist_gain;
use crate::playlist::ruler::{RulerMode, format_time, time_marks, time_step};
use crate::shared::{
    config::*,
    snap::{LineKind, bar_label_stride, grid_spacing, line_kind},
};
use crate::{
    piano_roll::{keyboard, paint as piano},
    playlist::paint as playlist,
};

mod arrangement;
mod lane;
mod rows;

struct Label {
    text: SharedString,
    bounds: Bounds<Pixels>,
    color: Hsla,
    /// Space between the left edge of `bounds` and the text.
    inset: Pixels,
}

impl Label {
    fn new(text: impl Into<SharedString>, bounds: Bounds<Pixels>, color: Hsla) -> Self {
        let text = text.into();
        let text = if text.contains(['\n', '\r']) {
            text.replace(['\n', '\r'], " ").into()
        } else {
            text
        };
        Self {
            text,
            bounds,
            color,
            inset: px(LABEL_INSET),
        }
    }

    fn inset(mut self, inset: f32) -> Self {
        self.inset = px(inset);
        self
    }

    fn paint(self, window: &mut Window, cx: &mut App) {
        if self.bounds.size.width <= self.inset || self.bounds.size.height <= px(0.0) {
            return;
        }
        let run = TextRun {
            len: self.text.len(),
            font: window.text_style().font(),
            color: self.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(self.text, px(LABEL_SIZE), &[run], None);
        let origin = self.bounds.origin + point(self.inset, px(0.0));
        let mask = ContentMask {
            bounds: self.bounds,
        };
        window.with_content_mask(Some(mask), |window| {
            let _ = line.paint(
                origin,
                self.bounds.size.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        });
    }
}

pub(crate) fn quad(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla) {
    if bounds.size.width > px(0.0) && bounds.size.height > px(0.0) {
        window.paint_quad(fill(bounds, color));
    }
}

/// Green downward triangle on the ruler at the play position.
pub(crate) fn paint_play_marker(ruler: Bounds<Pixels>, x: f32, color: Hsla, window: &mut Window) {
    let tip = point(ruler.left() + px(x.floor() + LINE / 2.0), ruler.bottom());
    let half = px(PLAY_MARKER_WIDTH / 2.0);
    let top = tip.y - px(PLAY_MARKER_HEIGHT);
    let mut path = PathBuilder::fill();
    path.move_to(point(tip.x - half, top));
    path.line_to(point(tip.x + half, top));
    path.line_to(tip);
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

pub(crate) fn paint_playhead(grid: Bounds<Pixels>, x: f32, color: Hsla, window: &mut Window) {
    let origin = grid.origin + point(px(x.floor()), px(0.0));
    quad(
        window,
        Bounds::new(origin, size(px(LINE), grid.size.height)),
        color,
    );
}

impl Editor {
    /// Start and end of the selected items, shown as the timeline selection.
    fn selection_extent(&self) -> Option<(Tick, Tick)> {
        if self.selection.is_empty() {
            return None;
        }
        self.model
            .items
            .iter()
            .filter(|item| self.selection.contains(&item.id()))
            .fold(None, |extent, item| {
                Some(
                    extent.map_or((item.start(), item.end()), |(start, end): (Tick, Tick)| {
                        (start.min(item.start()), end.max(item.end()))
                    }),
                )
            })
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        let palette = *theme(cx);
        let layout = self.layout.get();
        let mut labels = Vec::new();
        window.with_content_mask(
            Some(ContentMask {
                bounds: layout.bounds,
            }),
            |window| {
                self.paint_rows(layout, palette, window, cx, &mut labels);
                self.paint_grid(layout, palette, window, &mut labels);
                if self.kind == Kind::Playlist {
                    self.paint_arrangement(layout, palette, window, cx, &mut labels);
                }
                self.paint_items(layout, palette, window, cx, &mut labels);
                self.paint_velocity(layout, palette, window);
                if let Some(rectangle) = self.preview.rectangle {
                    quad(
                        window,
                        rectangle.intersect(&layout.grid()),
                        palette.colors.selection,
                    );
                }
                if let Some(x) = self.preview.slice_x {
                    paint_playhead(
                        layout.grid(),
                        f32::from(x - layout.grid().left()),
                        palette.colors.accent,
                        window,
                    );
                }
                for label in labels {
                    label.paint(window, cx);
                }
            },
        );
        if self.kind == Kind::PianoRoll {
            self.paint_scrollbar(layout, palette, window);
        }
    }

    fn paint_grid(
        &self,
        layout: Layout,
        palette: Theme,
        window: &mut Window,
        labels: &mut Vec<Label>,
    ) {
        let grid = layout.grid();
        let ruler = layout.ruler_bounds();
        quad(window, ruler, palette.colors.ruler);
        quad(window, layout.marker_lane(), palette.colors.ruler);
        if let Some((start, end)) = self.selection_extent() {
            let left = grid.left() + px(self.viewport.x(start).max(0.0));
            let right = grid.left() + px(self.viewport.x(end).min(layout.width()));
            if right > left {
                quad(
                    window,
                    Bounds::new(
                        point(left, ruler.top()),
                        size(right - left, ruler.size.height),
                    ),
                    palette.colors.timeline_selection,
                );
            }
        }
        if self.kind == Kind::PianoRoll && self.model.pattern_end != Tick::ZERO {
            let end = self.viewport.x(self.model.pattern_end);
            if end < layout.width() {
                let x = grid.left() + px(end.max(0.0));
                let after = Bounds::new(
                    point(x, grid.top()),
                    size(grid.right() - x, grid.size.height),
                );
                quad(
                    window,
                    after,
                    palette.colors.border.opacity(PATTERN_END_ALPHA),
                );
                if end >= 0.0 {
                    paint_playhead(grid, end, palette.colors.text_muted, window);
                }
            }
        }
        let range = self.viewport.visible(layout.width());
        let time_ruler = self.kind == Kind::Playlist && self.ruler == RulerMode::Time;
        if time_ruler {
            self.paint_time_ruler(layout, ruler, palette, window, labels);
        }
        // Each time signature segment draws its own grid from its start.
        let segments = self.model.meter.segments();
        for (index, segment) in segments.iter().enumerate() {
            let start = segment.start.0;
            let end = segments
                .get(index + 1)
                .map_or(u64::MAX, |next| next.start.0);
            let (from, until) = (range.start.0.max(start), range.end.0.min(end));
            if from >= until {
                continue;
            }
            let signature = segment.signature;
            let bar = ticks_per_bar(signature).0.max(1);
            let spacing = grid_spacing(self.viewport.scale, signature).max(1);
            let stride = bar_label_stride(self.viewport.scale, signature);
            let first = (from - start).div_ceil(spacing).saturating_mul(spacing);
            for offset in (first..until - start).step_by(spacing as usize) {
                let x = grid.left() + px(self.viewport.x(Tick(start + offset)).floor());
                let kind = line_kind(offset, signature);
                let bar_line = kind == LineKind::Bar;
                let color = match kind {
                    LineKind::Bar => palette.colors.grid_bar,
                    LineKind::Beat => palette.colors.grid_beat,
                    LineKind::Step => palette.colors.grid_step,
                };
                let line = Bounds::new(point(x, grid.top()), size(px(LINE), grid.size.height));
                quad(window, line.intersect(&grid), color);
                if bar_line && !time_ruler && (offset / bar).is_multiple_of(stride) {
                    let label_span = spacing.max(bar.saturating_mul(stride));
                    let width = (grid.right() - x)
                        .min(px((label_span as f64 * self.viewport.scale) as f32));
                    let bounds = Bounds::new(point(x, ruler.top()), size(width, ruler.size.height));
                    labels.push(Label::new(
                        (segment.first_bar + offset / bar + 1).to_string(),
                        bounds,
                        palette.colors.text_muted,
                    ));
                }
            }
        }
    }

    /// Song time labels at round seconds, placed through the tempo map.
    fn paint_time_ruler(
        &self,
        layout: Layout,
        ruler: Bounds<Pixels>,
        palette: Theme,
        window: &mut Window,
        labels: &mut Vec<Label>,
    ) {
        let grid = layout.grid();
        let width = layout.width();
        let start = self.viewport.left;
        let end = start + f64::from(width) / self.viewport.scale;
        let map = &self.model.tempo;
        let step = time_step(map, start, end, width);
        let mut marks = time_marks(map, start, end, step).peekable();
        while let Some(mark) = marks.next() {
            let x = grid.left() + px(self.viewport.x_at(mark.tick).floor());
            if x < grid.left() || x >= grid.right() {
                continue;
            }
            let next = marks.peek().map_or(grid.right(), |next| {
                grid.left() + px(self.viewport.x_at(next.tick).floor())
            });
            let tick = Bounds::new(point(x, ruler.top()), size(px(LINE), ruler.size.height));
            quad(window, tick, palette.colors.grid_bar);
            let bounds = Bounds::new(
                point(x, ruler.top()),
                size(next.min(grid.right()) - x, ruler.size.height),
            );
            labels.push(Label::new(
                format_time(mark.seconds, step),
                bounds,
                palette.colors.text_muted,
            ));
        }
    }

    fn paint_items(
        &self,
        layout: Layout,
        palette: Theme,
        window: &mut Window,
        cx: &App,
        labels: &mut Vec<Label>,
    ) {
        let grid = layout.grid();
        let ticks = self.viewport.visible(layout.width());
        let rows = self
            .model
            .visible_rows(self.viewport, f32::from(grid.size.height));
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        let samples = state.samples.read(cx);
        let frame_scale = frames_per_tick(state.engine.read(cx).sample_rate(), project.tempo);
        let items = &self.model.items;
        let candidates = self.model.spans.candidates(items, ticks.clone());
        let rest = items[candidates]
            .iter()
            .filter(|item| !self.preview.hidden.contains(&item.id()));
        // Built on the first audio clip drawn: crossfade lookups then scan
        // only the clips near each one instead of the whole playlist.
        let mut neighbors: Option<studio_core::ClipNeighbors> = None;
        window.with_content_mask(Some(ContentMask { bounds: grid }), |window| {
            if self.kind == Kind::PianoRoll && self.settings.ghosts {
                let ghost = palette.colors.text_muted.opacity(GHOST_ALPHA);
                let candidates = self
                    .model
                    .ghost_spans
                    .candidates(&self.model.ghosts, ticks.clone());
                for item in &self.model.ghosts[candidates] {
                    if item.end() > ticks.start && rows.contains(&item.row()) {
                        piano::note_face(
                            self.model.item_bounds(item, layout, self.viewport),
                            ghost,
                            window,
                        );
                    }
                }
            }
            let candidates = self
                .model
                .repeat_spans
                .candidates(&self.model.repeats, ticks.clone());
            for item in &self.model.repeats[candidates] {
                // A note being dragged leaves its old repeats behind.
                if let Item::Note(note) = item
                    && item.end() > ticks.start
                    && rows.contains(&item.row())
                    && !self.preview.hidden.contains(&item.id())
                {
                    let color = piano::note_color(note, false, palette.colors);
                    piano::note_face(
                        self.model.item_bounds(item, layout, self.viewport),
                        color.opacity(REPEAT_ALPHA),
                        window,
                    );
                }
            }
            for item in rest.chain(&self.preview.items) {
                if item.end() <= ticks.start
                    || item.start() >= ticks.end
                    || !rows.contains(&item.row())
                {
                    continue;
                }
                let bounds = self.model.item_bounds(item, layout, self.viewport);
                let selected = self.selection.contains(&item.id());
                match item {
                    Item::Note(note) => {
                        let color = piano::note_color(note, selected, palette.colors);
                        piano::note_face(bounds, color, window);
                        let visible = bounds.intersect(&grid);
                        let show_name = visible.size.width >= px(NOTE_LABEL_MIN_WIDTH);
                        if !show_name && note.expr.glide == studio_core::Glide::Off {
                            continue;
                        }
                        let ink = palette.colors.ink_on(color);
                        piano::glide_mark(note, bounds, ink, window);
                        if show_name {
                            labels.push(Label::new(keyboard::note_name(note.key), visible, ink));
                        }
                    }
                    &Item::Clip { clip, row } => {
                        let muted = clip.muted || project.playlist.tracks[row].muted;
                        let preview = match clip.source {
                            studio_core::ClipSource::Pattern { pattern, .. } => {
                                self.previews.pattern(project, pattern)
                            }
                            _ => None,
                        };
                        let (title, base, sample) = playlist::title_color(
                            clip,
                            project,
                            preview.as_deref(),
                            &self.clips,
                            palette.colors,
                        );
                        let face = playlist::face(base, muted, selected, palette.colors);
                        playlist::surface(bounds, face, palette.colors, window);
                        let ink = playlist::ink(face, muted, palette.colors);
                        let visible = bounds.intersect(&grid);
                        playlist::type_icon(clip.source, bounds, visible, ink, window);
                        let place = playlist::title_bounds(clip.source, bounds, visible);
                        if let Some(title) = title
                            && place.size.width > px(MIN_TITLE_WIDTH)
                        {
                            labels.push(Label::new(title, place, ink).inset(0.0));
                        }
                        let ink = playlist::overview_ink(muted, palette.colors);
                        let body = playlist::body(bounds);
                        let visible = body.intersect(&grid);
                        if let studio_core::ClipSource::Pattern { offset, .. } = clip.source
                            && let Some(preview) = &preview
                        {
                            playlist::miniature(
                                preview,
                                offset,
                                clip.length,
                                body,
                                visible,
                                ink,
                                window,
                            );
                        }
                        if let studio_core::ClipSource::Automation { automation, .. } = clip.source
                            && let Some(automation) = project.automation(automation)
                        {
                            playlist::envelope(
                                clip,
                                automation,
                                body,
                                visible,
                                ink,
                                &self.clips,
                                window,
                            );
                        }
                        if let Some(id) = sample
                            && let Some(peaks) = samples
                                .peaks(id)
                                .or_else(|| self.preview_peaks.get(&id).cloned())
                        {
                            // A stretched clip covers fewer sample frames per tick.
                            let frame_scale = match clip.source {
                                studio_core::ClipSource::Audio { audio, .. } => {
                                    frame_scale / audio.time_ratio(project.tempo)
                                }
                                _ => frame_scale,
                            };
                            playlist::waveform(
                                clip,
                                body,
                                visible,
                                &peaks,
                                frame_scale,
                                ink,
                                &self.clips,
                                window,
                            );
                        }
                        if matches!(clip.source, studio_core::ClipSource::Audio { .. })
                            && let Some(fades) = neighbors
                                .get_or_insert_with(|| {
                                    studio_core::ClipNeighbors::new(&project.playlist.clips)
                                })
                                .fades(&clip)
                        {
                            crate::playlist::fades::paint(
                                &clip, fades, bounds, body, visible, ink, window,
                            );
                            playlist_gain::paint(&clip, bounds, visible, ink, window);
                            if let Some((text, place)) = playlist_gain::label(&clip, visible) {
                                labels.push(Label::new(text, place, ink));
                            }
                        }
                    }
                }
            }
        });
    }
}
