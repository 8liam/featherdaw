//! Painting the key grid and the notes. A note is a feather: a vane as wide
//! as the voice is loud, along the pitch it will have, with that pitch as
//! its quill. The pitch as sung stays behind it as a thin line.

use std::sync::Arc;

use gpui::{
    App, Bounds, ContentMask, Hsla, PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun,
    Window, fill, point, px, size,
};
use studio_media::pitch::{PitchDoc, PitchNote};
use studio_ui::ThemeColors;

use super::config::*;
use super::types::View;
use crate::piano_roll::keyboard::{black, key_color, note_name};
use crate::playlist::ruler::{format_time, step_for};
use crate::shared::types::quad;

/// What one paint of the grid needs.
pub(super) struct GridPaint {
    pub(super) doc: PitchDoc,
    pub(super) shifts: Arc<Vec<f32>>,
    pub(super) loudest: f32,
    pub(super) selection: std::collections::BTreeSet<usize>,
    pub(super) marquee: Option<(Point<Pixels>, Point<Pixels>)>,
    pub(super) view: View,
    pub(super) colors: ThemeColors,
}

/// The key grid inside the canvas: right of the keyboard, below the ruler.
pub(super) fn grid_bounds(canvas: Bounds<Pixels>) -> Bounds<Pixels> {
    let inset = point(px(KEYS_WIDTH), px(RULER_HEIGHT));
    let width = (canvas.size.width - inset.x).max(px(0.0));
    let height = (canvas.size.height - inset.y).max(px(0.0));
    Bounds::new(canvas.origin + inset, size(width, height))
}

/// One point along a feather, in window pixels.
#[derive(Debug, Clone, Copy)]
struct Barb {
    x: f32,
    /// Pitch after the edits, and as sung.
    y: f32,
    sung: f32,
    /// Half height of the vane.
    half: f32,
}

fn text(
    content: impl Into<SharedString>,
    origin: Point<Pixels>,
    height: f32,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let content = content.into();
    let run = TextRun {
        len: content.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(content, px(LABEL_SIZE), &[run], None);
    let _ = line.paint(origin, px(height), TextAlign::Left, None, window, cx);
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
}

impl GridPaint {
    pub(super) fn paint(&self, canvas: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let grid = grid_bounds(canvas);
        quad(window, canvas, self.colors.background);
        window.with_content_mask(Some(ContentMask { bounds: grid }), |window| {
            self.rows(grid, window);
        });
        self.ruler(canvas, grid, window, cx);
        window.with_content_mask(Some(ContentMask { bounds: grid }), |window| {
            for (index, note) in self.doc.notes.iter().enumerate() {
                let left = self.view.x(note.out_start as f64, grid);
                let right = self.view.x(note.out_end as f64, grid);
                if right >= f32::from(grid.left()) && left <= f32::from(grid.right()) {
                    self.note(index, note, (left, right), grid, window, cx);
                }
            }
            if let Some((a, b)) = self.marquee {
                let (left, top) = (a.x.min(b.x), a.y.min(b.y));
                let area = size(a.x.max(b.x) - left, a.y.max(b.y) - top);
                let bounds = Bounds::new(point(left, top), area);
                quad(window, bounds, self.colors.selection);
            }
        });
        self.keys(canvas, grid, window, cx);
    }

    /// The keys on screen with the top of their row.
    fn visible_keys(&self, grid: Bounds<Pixels>) -> impl Iterator<Item = (u8, f32)> {
        let view = self.view;
        let highest = view.top.ceil().clamp(0.0, studio_media::pitch::KEY_MAX) as u8;
        (0..=highest)
            .rev()
            .map(move |key| (key, view.y(f32::from(key) + 0.5, grid)))
            .take_while(move |(_, y)| *y < f32::from(grid.bottom()))
    }

    fn rows(&self, grid: Bounds<Pixels>, window: &mut Window) {
        let colors = self.colors;
        let scale = self.doc.settings.scale;
        let (left, width) = (f32::from(grid.left()), f32::from(grid.size.width));
        for (key, y) in self.visible_keys(grid) {
            let row = rect(left, y, width, self.view.row);
            let face = if black(key) {
                colors.grid_row_alt
            } else {
                colors.grid_row
            };
            quad(window, row, face);
            if scale.active() && !scale.contains(key) {
                quad(window, row, colors.background.opacity(OUT_OF_SCALE_ALPHA));
            } else if scale.active() && scale.is_root(key) {
                quad(window, row, colors.accent.opacity(ROOT_ALPHA));
            }
            quad(window, rect(left, y, width, 1.0), colors.grid_step);
        }
    }

    fn ruler(
        &self,
        canvas: Bounds<Pixels>,
        grid: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colors = self.colors;
        let (left, width) = (f32::from(canvas.left()), f32::from(canvas.size.width));
        let top = f32::from(canvas.top());
        quad(window, rect(left, top, width, RULER_HEIGHT), colors.ruler);
        let rate = f64::from(self.doc.track.sample_rate.max(1));
        let shown = self.view.frames / rate;
        let step = step_for(f64::from(f32::from(grid.size.width)) / shown.max(f64::EPSILON));
        let first = (self.view.start / rate / step.seconds).ceil().max(0.0) as u64;
        let marks = (first..).map(|index| index as f64 * step.seconds);
        for seconds in marks {
            let x = self.view.x(seconds * rate, grid);
            if x >= f32::from(grid.right()) {
                break;
            }
            let height = f32::from(canvas.size.height);
            quad(window, rect(x.floor(), top, 1.0, height), colors.grid_beat);
            let origin = point(px(x + LABEL_INSET), px(top));
            let label = format_time(seconds, step);
            text(label, origin, RULER_HEIGHT, colors.text_muted, window, cx);
        }
    }

    fn keys(
        &self,
        canvas: Bounds<Pixels>,
        grid: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colors = self.colors;
        let left = f32::from(canvas.left());
        let strip = Bounds::new(
            point(canvas.left(), grid.top()),
            size(px(KEYS_WIDTH), grid.size.height),
        );
        window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
            for (key, y) in self.visible_keys(grid) {
                let face = rect(left, y, KEYS_WIDTH - 1.0, self.view.row - 1.0);
                quad(window, face, key_color(key, colors));
                if key.is_multiple_of(studio_core::KEYS_PER_OCTAVE)
                    || self.view.row >= NAME_ROW_HEIGHT
                {
                    let ink = key_color(if black(key) { 0 } else { 1 }, colors);
                    let origin = point(px(left + LABEL_INSET), px(y));
                    text(note_name(key), origin, self.view.row, ink, window, cx);
                }
            }
        });
    }

    /// Points along a note, `POINT_PIXELS` apart or one a hop. The part of a
    /// note outside the grid gets none.
    fn barbs(
        &self,
        note: &PitchNote,
        (left, right): (f32, f32),
        grid: Bounds<Pixels>,
    ) -> Vec<Barb> {
        let hops = self.doc.hops(note);
        let count = (((right - left) / POINT_PIXELS) as usize).clamp(1, hops.len().max(1));
        let span = right - left;
        let shown = f32::from(grid.left()) - span.min(TAPER_PIXELS)
            ..=f32::from(grid.right()) + span.min(TAPER_PIXELS);
        let mut last = note.center;
        let mut barbs = Vec::new();
        for step in 0..=count {
            let share = step as f32 / count as f32;
            let x = left + share * span;
            if !shown.contains(&x) {
                continue;
            }
            let hop = hops.start + (share * hops.len().saturating_sub(1) as f32).round() as usize;
            // A breath inside a note keeps the pitch before it.
            let sung = self
                .doc
                .track
                .pitch
                .get(hop)
                .copied()
                .flatten()
                .unwrap_or(last);
            last = sung;
            let shift = self.shifts.get(hop).copied().unwrap_or(0.0);
            let level = self.doc.track.level.get(hop).copied().unwrap_or(0.0);
            let loud = (level / self.loudest).clamp(0.0, 1.0).sqrt();
            let tip = ((x - left).min(right - x) / TAPER_PIXELS).clamp(0.0, 1.0);
            let rows = FEATHER_ROWS_MIN + loud * (FEATHER_ROWS - FEATHER_ROWS_MIN);
            barbs.push(Barb {
                x,
                y: self.view.y(sung + shift, grid),
                sung: self.view.y(sung, grid),
                half: rows * self.view.row * tip.sqrt(),
            });
        }
        barbs
    }

    fn note(
        &self,
        index: usize,
        note: &PitchNote,
        ends: (f32, f32),
        grid: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colors = self.colors;
        let selected = self.selection.contains(&index);
        let (left, right) = ends;
        let vane = if selected {
            colors.note_selected
        } else {
            colors.clip_audio
        };
        // The key the note lands on.
        let target = self.doc.target(note);
        let row = rect(
            left,
            self.view.y(target.round() + 0.5, grid),
            right - left,
            self.view.row,
        );
        let radius = px(TARGET_RADIUS);
        window.paint_quad(fill(row, vane.opacity(TARGET_ALPHA)).corner_radii(radius));

        let barbs = self.barbs(note, ends, grid);
        if barbs.len() < 2 {
            return;
        }
        let along = |y: fn(&Barb) -> f32, width: f32, color: Hsla, window: &mut Window| {
            let mut path = PathBuilder::stroke(px(width));
            for (step, barb) in barbs.iter().enumerate() {
                let to = point(px(barb.x), px(y(barb)));
                if step == 0 {
                    path.move_to(to);
                } else {
                    path.line_to(to);
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        };
        let sung = colors.text_muted.opacity(SUNG_ALPHA);
        along(|barb| barb.sung, SUNG_WIDTH, sung, window);
        let mut feather = PathBuilder::fill();
        let upper = barbs.iter().map(|barb| (barb.x, barb.y - barb.half));
        let lower = barbs.iter().rev().map(|barb| (barb.x, barb.y + barb.half));
        for (step, (x, y)) in upper.chain(lower).enumerate() {
            let to = point(px(x), px(y));
            if step == 0 {
                feather.move_to(to);
            } else {
                feather.line_to(to);
            }
        }
        feather.close();
        if let Ok(path) = feather.build() {
            window.paint_path(path, vane.opacity(FEATHER_ALPHA));
        }
        let quill = if selected { colors.accent } else { colors.text };
        along(|barb| barb.y, QUILL_WIDTH, quill, window);
        if right - left >= NAME_NOTE_WIDTH {
            let cents = ((target - target.round()) * PERCENT).round() as i32;
            let key = target.round().clamp(0.0, studio_media::pitch::KEY_MAX) as u8;
            let name = if cents == 0 {
                note_name(key)
            } else {
                format!("{} {cents:+}", note_name(key))
            };
            let below = self.view.y(target - 0.5, grid);
            let origin = point(px(left + LABEL_INSET), px(below));
            text(
                name,
                origin,
                LABEL_SIZE + LABEL_INSET,
                colors.text_muted,
                window,
                cx,
            );
        }
    }
}
