//! Playlist arrangement overlays: the time selection, time markers and the
//! clip menu glyph.

use gpui::{App, Bounds, Hsla, PathBuilder, Pixels, Window, point, px, size};
use studio_state::AppState;
use studio_ui::Theme;

use super::{Editor, Label, Layout, quad};
use crate::playlist::config::{
    CLIP_MENU_GLYPH_DEPTH, CLIP_MENU_INSET, CLIP_MENU_MIN_WIDTH, CLIP_MENU_SIZE, LOOP_GRID_ALPHA,
    LOOP_RULER_ALPHA, MARKER_FLAG_WIDTH, MARKER_LABEL_WIDTH,
};
use crate::shared::config::LINE;

impl Editor {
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
        let ruler = Bounds::new(
            point(grid.left(), layout.bounds.top()),
            size(grid.size.width, layout.ruler),
        );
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
        for marker in &playlist.markers {
            let x = self.viewport.x(marker.at);
            if x < 0.0 || x >= layout.width() {
                continue;
            }
            let left = grid.left() + px(x.floor());
            let color = palette.colors.text;
            quad(
                window,
                Bounds::new(point(left, ruler.top()), size(px(LINE), ruler.size.height)),
                color,
            );
            let mut flag = PathBuilder::fill();
            flag.move_to(point(left, ruler.top()));
            flag.line_to(point(left + px(MARKER_FLAG_WIDTH), ruler.top()));
            flag.line_to(point(left, ruler.top() + px(MARKER_FLAG_WIDTH)));
            flag.close();
            if let Ok(path) = flag.build() {
                window.paint_path(path, color);
            }
            let width = px(MARKER_LABEL_WIDTH).min(grid.right() - left);
            let text = match marker.signature {
                Some(signature) => format!(
                    "{} {}/{}",
                    marker.name, signature.numerator, signature.denominator
                ),
                None => marker.name.clone(),
            };
            labels.push(Label::new(
                text,
                Bounds::new(point(left, ruler.top()), size(width, ruler.size.height)),
                color,
            ));
        }
    }

    /// Paints the menu triangle in a clip's top-left corner and returns how
    /// far the title must move right to clear it.
    pub(super) fn clip_menu_glyph(
        &self,
        clip: Bounds<Pixels>,
        color: Hsla,
        window: &mut Window,
    ) -> Pixels {
        if clip.size.width < px(CLIP_MENU_MIN_WIDTH) {
            return px(0.0);
        }
        let origin = clip.origin + point(px(CLIP_MENU_INSET), px(CLIP_MENU_INSET));
        let side = px(CLIP_MENU_SIZE);
        let mut path = PathBuilder::fill();
        path.move_to(origin);
        path.line_to(origin + point(side, px(0.0)));
        path.line_to(origin + point(side / 2.0, side * CLIP_MENU_GLYPH_DEPTH));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
        px(CLIP_MENU_INSET * 2.0 + CLIP_MENU_SIZE)
    }
}
