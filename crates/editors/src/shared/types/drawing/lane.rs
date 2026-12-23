//! The event lane under the notes, its divider and the piano roll's scrollbar.

use gpui::{Bounds, ContentMask, Hsla, Pixels, Window, fill, point, px, size};
use studio_ui::Theme;

use super::{Editor, Item, Layout, quad};
use crate::piano_roll::{curve_lane, paint as piano, velocity_lane};
use crate::shared::config::*;
use crate::shared::scrollbar;

/// The dots in the middle of the lane divider that mark it as draggable.
fn paint_grip(divider: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let dot = px(GRIP_DOT_SIZE);
    let span = px(GRIP_DOT_PITCH) * (GRIP_DOTS - 1) as f32 + dot;
    let origin = divider.center() - point(span / 2.0, dot / 2.0);
    for index in 0..GRIP_DOTS {
        let left = origin + point(px(GRIP_DOT_PITCH) * index as f32, px(0.0));
        quad(window, Bounds::new(left, size(dot, dot)), color);
    }
}

impl Editor {
    pub(super) fn paint_scrollbar(&self, layout: Layout, palette: Theme, window: &mut Window) {
        let content = self.model.content_height();
        if let Some(thumb) = scrollbar::thumb(layout.scrollbar(), content, self.viewport.scroll_y) {
            let thumb = thumb.dilate(-px(SCROLLBAR_THUMB_INSET));
            window.paint_quad(
                fill(thumb, palette.colors.tool_bevel).corner_radii(thumb.size.width / 2.0),
            );
        }
    }

    /// The divider with its grip, then the lane's bars or curves. The lane's
    /// name is a button over the space beside it.
    pub(super) fn paint_velocity(&self, layout: Layout, palette: Theme, window: &mut Window) {
        if layout.velocity <= px(0.0) {
            return;
        }
        let lane = velocity_lane::bounds(layout);
        quad(window, lane, palette.colors.panel);
        if let Some(divider) = layout.lane_divider() {
            paint_grip(divider, palette.colors.text_muted, window);
        }
        let target = self.piano.lane;
        if let Some(param) = target.automation() {
            window.with_content_mask(Some(ContentMask { bounds: lane }), |window| {
                let color = palette.colors.accent;
                for point in self.lane_events(param) {
                    let x = lane.left() + px(self.viewport.x(point.time).floor());
                    let bar = velocity_lane::bar(lane, x, point.value);
                    quad(window, bar, color);
                    let head = velocity_lane::head(bar);
                    window.paint_quad(fill(head, color).corner_radii(head.size.width / 2.0));
                }
            });
            return;
        }
        let ticks = self.viewport.visible(layout.width());
        if let Some(kind) = target.curve() {
            let span = self.model.bend_span();
            let shown = self.model.spans.candidates(&self.model.items, ticks);
            let items = self.model.items[shown]
                .iter()
                .filter(|item| !self.preview.hidden.contains(&item.id()));
            window.with_content_mask(Some(ContentMask { bounds: lane }), |window| {
                let middle = velocity_lane::bar(
                    lane,
                    lane.left(),
                    curve_lane::height(kind, kind.neutral(), span),
                )
                .top();
                quad(
                    window,
                    Bounds::new(point(lane.left(), middle), size(lane.size.width, px(LINE))),
                    palette.colors.border,
                );
                for item in items.chain(&self.preview.items) {
                    let Item::Note(note) = item else {
                        continue;
                    };
                    let selected = self.selection.contains(&item.id());
                    let color = piano::note_color(note, selected, palette.colors);
                    let x = |at| self.viewport.x(at);
                    curve_lane::paint(note, kind, span, lane, x, color, window);
                }
            });
            return;
        }
        let start = self
            .model
            .items
            .partition_point(|item| item.start() < ticks.start);
        let end = self
            .model
            .items
            .partition_point(|item| item.start() < ticks.end);
        let items = self.model.items[start..end]
            .iter()
            .filter(|item| !self.preview.hidden.contains(&item.id()));
        window.with_content_mask(Some(ContentMask { bounds: lane }), |window| {
            // Bars on the same pixel column overlap, so only the tallest is painted.
            let mut column: Option<(f32, studio_core::Note, bool)> = None;
            let flush = |column: Option<(f32, studio_core::Note, bool)>, window: &mut Window| {
                if let Some((x, note, selected)) = column {
                    let color = piano::note_color(&note, selected, palette.colors);
                    let bar = velocity_lane::bar(lane, lane.left() + px(x), target.value(&note));
                    quad(window, bar, color);
                    let head = velocity_lane::head(bar);
                    window.paint_quad(fill(head, color).corner_radii(head.size.width / 2.0));
                }
            };
            for item in items.chain(&self.preview.items) {
                let Item::Note(note) = item else {
                    continue;
                };
                let x = self.viewport.x(note.start).floor();
                let selected = !self.selection.is_empty() && self.selection.contains(&item.id());
                match &mut column {
                    Some((at, tallest, any_selected)) if *at == x => {
                        if target.value(note) > target.value(tallest) {
                            *tallest = note.clone();
                        }
                        *any_selected |= selected;
                    }
                    _ => flush(column.replace((x, note.clone(), selected)), window),
                }
            }
            flush(column, window);
        });
    }
}
