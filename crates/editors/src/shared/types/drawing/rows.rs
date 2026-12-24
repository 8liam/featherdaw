//! The rows behind the items: track chips with their lanes, or keys.

use gpui::{App, Bounds, ContentMask, Edges, Pixels, Window, fill, point, px, size};
use studio_core::PlaylistTrack;
use studio_state::AppState;
use studio_ui::{FlIcon, Theme};

use super::{Editor, Kind, Label, Layout, quad};
use crate::piano_roll::config::{SCALE_OUT_ALPHA, SCALE_ROOT_ALPHA};
use crate::piano_roll::keyboard;
use crate::shared::config::*;

impl Editor {
    pub(super) fn paint_rows(
        &self,
        layout: Layout,
        palette: Theme,
        window: &mut Window,
        cx: &App,
        labels: &mut Vec<Label>,
    ) {
        let grid = layout.grid();
        let bounds = layout.bounds;
        if self.kind == Kind::Playlist {
            // The space around the track chips and over them.
            let column = size(layout.header, bounds.size.height);
            quad(
                window,
                Bounds::new(bounds.origin, column),
                palette.colors.panel,
            );
        }
        let project = AppState::global(cx).project.read(cx).project();
        let rows = Bounds::from_corners(point(bounds.left(), grid.top()), grid.bottom_right());
        window.with_content_mask(Some(ContentMask { bounds: rows }), |window| {
            for row in self
                .model
                .visible_rows(self.viewport, f32::from(grid.size.height))
            {
                let top = self.model.row_top(row, self.viewport, grid);
                let height = self.model.row_height(row);
                let line_left = match self.kind {
                    Kind::Playlist => {
                        let track = &project.playlist.tracks[row];
                        let chip = layout.track_chip(top, height);
                        self.paint_track(row, track, chip, palette, window);
                        self.label_track(row, track, chip, palette, window, labels, rows);
                        grid.left()
                    }
                    Kind::PianoRoll => {
                        let key = MAX_KEY - row as u8;
                        self.paint_key_lane(key, layout, top, height, palette, window);
                        let header =
                            Bounds::new(point(bounds.left(), top), size(layout.header, height));
                        paint_key(key, header, rows, palette, window, labels);
                        bounds.left()
                    }
                };
                let line = Bounds::from_corners(
                    point(line_left, top + height - px(LINE)),
                    point(grid.right(), top + height),
                );
                quad(window, line, palette.colors.border);
            }
        });
    }

    /// The chip of track `row` with its color bar and mute light.
    fn paint_track(
        &self,
        row: usize,
        track: &PlaylistTrack,
        chip: Bounds<Pixels>,
        palette: Theme,
        window: &mut Window,
    ) {
        let color = if row == self.selected_row {
            palette.colors.selected
        } else {
            palette.colors.panel
        };
        let track_color = Theme::project_color(track.color);
        window.paint_quad(
            fill(chip, color.blend(track_color.opacity(TRACK_TINT_ALPHA)))
                .corner_radii(px(TRACK_CHIP_CORNER))
                .border_widths(Edges {
                    left: px(TRACK_BAR_WIDTH),
                    ..Edges::default()
                })
                .border_color(track_color),
        );
        let led = if track.muted {
            palette.colors.led_off
        } else {
            palette.colors.led_on
        };
        let side = px(TRACK_LED_SIZE);
        let inset = px(TRACK_LED_INSET) + side;
        let light = Bounds::new(chip.bottom_right() - point(inset, inset), size(side, side));
        window.paint_quad(
            fill(light, led)
                .corner_radii(side / 2.0)
                // A locked switch gets a ring, so solos visibly skip it.
                .border_widths(if track.mute_locked { px(LINE) } else { px(0.0) })
                .border_color(palette.colors.text),
        );
    }

    /// The icon and name at the top of a track's chip. A grouped track is
    /// indented under its parent.
    #[allow(
        clippy::too_many_arguments,
        reason = "one call site, in the row paint pass"
    )]
    fn label_track(
        &self,
        row: usize,
        track: &PlaylistTrack,
        chip: Bounds<Pixels>,
        palette: Theme,
        window: &mut Window,
        labels: &mut Vec<Label>,
        visible: Bounds<Pixels>,
    ) {
        let mut inset = px(TRACK_BAR_WIDTH + TRACK_NAME_INSET);
        if track.grouped {
            inset += px(TRACK_GROUP_INDENT);
        }
        if let Some(icon) = track.icon {
            let glyph = Bounds::new(
                chip.origin + point(inset, px(TRACK_ICON_INSET)),
                size(px(TRACK_ICON_SIZE), px(TRACK_ICON_SIZE)),
            );
            if glyph.bottom() <= chip.bottom() {
                FlIcon::for_channel_icon(icon).paint(glyph, palette.colors.text, window);
                inset += px(TRACK_ICON_SIZE + TRACK_ICON_INSET);
            }
        }
        if let Some(name) = self.model.track_names.get(row) {
            let place = Bounds::new(
                chip.origin + point(inset, px(0.0)),
                size(
                    (chip.size.width - inset).max(px(0.0)),
                    chip.size.height.min(px(TRACK_NAME_HEIGHT)),
                ),
            );
            labels.push(
                Label::new(name.clone(), place.intersect(&visible), palette.colors.text).inset(0.0),
            );
        }
    }

    /// The lane of `key` behind the notes, shaded by the chosen scale.
    fn paint_key_lane(
        &self,
        key: u8,
        layout: Layout,
        top: Pixels,
        height: Pixels,
        palette: Theme,
        window: &mut Window,
    ) {
        let grid = layout.grid();
        let lane = Bounds::new(point(grid.left(), top), size(grid.size.width, height));
        let background = if keyboard::black(key) {
            palette.colors.grid_row_alt
        } else {
            palette.colors.grid_row
        };
        quad(window, lane, background);
        let scale = self.piano.scale;
        if scale.active() && !scale.contains(key) {
            quad(window, lane, palette.colors.border.opacity(SCALE_OUT_ALPHA));
        } else if scale.active() && scale.is_root(key) {
            quad(
                window,
                lane,
                palette.colors.accent.opacity(SCALE_ROOT_ALPHA),
            );
        }
    }
}

/// One key of the keyboard. Its name sits right of the black keys.
fn paint_key(
    key: u8,
    header: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    palette: Theme,
    window: &mut Window,
    labels: &mut Vec<Label>,
) {
    let black_width = header.size.width * BLACK_KEY_SHARE;
    quad(window, header, palette.colors.white_key);
    if keyboard::black(key) {
        quad(
            window,
            Bounds::new(header.origin, size(black_width, header.size.height)),
            keyboard::key_color(key, palette.colors),
        );
    }
    if let Some(label) = keyboard::label(key) {
        let place = Bounds::from_corners(
            header.origin + point(black_width, px(0.0)),
            header.bottom_right(),
        );
        labels.push(Label::new(
            label,
            place.intersect(&visible),
            palette.colors.black_key,
        ));
    }
}
