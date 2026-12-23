//! Playlist arrangement overlays: the time selection and the time markers.

use gpui::{App, Bounds, PathBuilder, Pixels, Window, point, px, size};
use studio_core::TimeMarker;
use studio_state::AppState;
use studio_ui::Theme;

use super::{Editor, Label, Layout, quad};
use crate::playlist::config::{
    LOOP_GRID_ALPHA, LOOP_RULER_ALPHA, MARKER_FLAG_WIDTH, MARKER_LABEL_WIDTH, MARKER_NAME_INSET,
};
use crate::shared::config::LINE;

/// Width of the name of a marker at `x`, up to the `next` marker and the
/// grid's right edge at `end`.
fn marker_label_width(x: f32, next: Option<f32>, end: f32) -> f32 {
    MARKER_LABEL_WIDTH.min(next.unwrap_or(end).min(end) - x)
}

impl Editor {
    /// The markers in view with the space each takes in the marker lane.
    /// Painting and clicks both use it.
    pub(in crate::shared::types) fn marker_cells<'a>(
        &'a self,
        markers: &'a [TimeMarker],
    ) -> impl Iterator<Item = (&'a TimeMarker, Bounds<Pixels>)> + 'a {
        let layout = self.layout.get();
        let lane = layout.marker_lane();
        markers
            .iter()
            .enumerate()
            .filter_map(move |(index, marker)| {
                let x = self.viewport.x(marker.at);
                if x < 0.0 || x >= layout.width() {
                    return None;
                }
                let next = markers[index + 1..]
                    .iter()
                    .find(|next| next.at > marker.at)
                    .map(|next| self.viewport.x(next.at));
                let width = marker_label_width(x, next, layout.width());
                let cell = Bounds::new(
                    point(lane.left() + px(x.floor()), lane.top()),
                    size(px(width), lane.size.height),
                );
                Some((marker, cell))
            })
    }

    /// The time selection band and shade, then the marker flags and names.
    pub(super) fn paint_arrangement(
        &self,
        layout: Layout,
        palette: Theme,
        window: &mut Window,
        cx: &App,
        labels: &mut Vec<Label>,
    ) {
        let grid = layout.grid();
        let ruler = layout.ruler_bounds();
        let playlist = &AppState::global(cx).project.read(cx).project().playlist;
        let region = match self.gesture.as_ref().map(|gesture| &gesture.mode) {
            Some(crate::shared::types::Mode::RulerSelect { .. }) => self.preview.loop_region,
            _ => playlist.loop_region,
        };
        if let Some(region) = region {
            let left = grid.left() + px(self.viewport.x(region.start).max(0.0));
            let right = grid.left() + px(self.viewport.x(region.end).min(layout.width()));
            if right > left {
                let width = right - left;
                let accent = palette.colors.accent;
                quad(
                    window,
                    Bounds::new(point(left, ruler.top()), size(width, ruler.size.height)),
                    accent.opacity(LOOP_RULER_ALPHA),
                );
                quad(
                    window,
                    Bounds::new(point(left, grid.top()), size(width, grid.size.height)),
                    accent.opacity(LOOP_GRID_ALPHA),
                );
            }
        }
        for (marker, cell) in self.marker_cells(&playlist.markers) {
            let color = palette.colors.text;
            quad(
                window,
                Bounds::new(cell.origin, size(px(LINE), cell.size.height)),
                color,
            );
            let mut flag = PathBuilder::fill();
            flag.move_to(cell.origin);
            flag.line_to(cell.origin + point(px(MARKER_FLAG_WIDTH), px(0.0)));
            flag.line_to(cell.origin + point(px(0.0), px(MARKER_FLAG_WIDTH)));
            flag.close();
            if let Ok(path) = flag.build() {
                window.paint_path(path, color);
            }
            let text = match marker.signature {
                Some(signature) => format!(
                    "{} {}/{}",
                    marker.name, signature.numerator, signature.denominator
                ),
                None => marker.name.clone(),
            };
            labels.push(Label::new(text, cell, color).inset(MARKER_NAME_INSET));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::marker_label_width;
    use crate::playlist::config::MARKER_LABEL_WIDTH;

    #[test]
    fn a_marker_name_ends_at_the_next_marker_and_at_the_grid() {
        assert_eq!(marker_label_width(10.0, None, 1000.0), MARKER_LABEL_WIDTH);
        assert_eq!(marker_label_width(10.0, Some(50.0), 1000.0), 40.0);
        assert_eq!(marker_label_width(980.0, None, 1000.0), 20.0);
    }
}
