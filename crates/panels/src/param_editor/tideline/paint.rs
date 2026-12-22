//! Painting of the graph under the nodes.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size};
use studio_plugin::EqualizerReadout;
use studio_plugin::builtin::tideline_view::{self as view, BANDS, BandView, Channel, Dynamics};
use studio_ui::ThemeColors;

use super::config::*;
use crate::param_editor::visual_view::line;

type Points = Vec<[f32; 2]>;

/// Everything one paint draws, as points from 0 to 1, y up.
pub(super) struct Curves {
    before: Points,
    after: Points,
    /// The selected band alone, as it is now.
    band: Points,
    band_color: Hsla,
    /// The response at rest, when the dynamics hold the live one elsewhere.
    resting: Option<Points>,
    live: Points,
    /// The side response, when it differs from the mid one.
    side: Option<Points>,
    moves: Vec<Move>,
    colors: ThemeColors,
}

/// Where a dynamic band may move, and where it is now.
struct Move {
    x: f32,
    from: f32,
    to: f32,
    now: f32,
    color: Hsla,
}

impl Curves {
    pub(super) fn new(
        bands: &[BandView; BANDS],
        live: &EqualizerReadout,
        selected: usize,
        colors: ThemeColors,
    ) -> Self {
        let rate = f64::from(live.sample_rate);
        let gains = live.band_gains.as_slice();
        let moving = gains.iter().any(|gain| gain.abs() >= MOVING_DB);
        let split = bands
            .iter()
            .any(|band| band.on && band.channel != Channel::Stereo);
        // The selected band alone, whatever plane it works on.
        let mut alone = bands[selected];
        alone.channel = Channel::Stereo;
        alone.on = true;
        let own = [gains.get(selected).copied().unwrap_or(0.0)];
        let moves = bands
            .iter()
            .enumerate()
            .filter(|(_, band)| band.on && band.dynamics != Dynamics::Off)
            .map(|(index, band)| {
                let gain = gains.get(index).copied().unwrap_or(0.0);
                let y = |offset: f64| view::gain_to_y(band.gain + offset) as f32;
                Move {
                    x: view::freq_to_x(band.freq) as f32,
                    from: y(0.0),
                    to: y(band.range),
                    now: y(f64::from(gain)),
                    color: band_color(index),
                }
            })
            .collect();
        Self {
            before: live.before.clone(),
            after: live.after.clone(),
            band: view::response(&[alone], &own, false, rate),
            band_color: band_color(selected),
            resting: moving.then(|| view::response(bands, &[], false, rate)),
            live: view::response(bands, gains, false, rate),
            side: split.then(|| view::response(bands, gains, true, rate)),
            moves,
            colors,
        }
    }
}

fn place(points: &[[f32; 2]], bounds: Bounds<Pixels>) -> Vec<Point<Pixels>> {
    points
        .iter()
        .map(|[x, y]| {
            point(
                bounds.origin.x + bounds.size.width * *x,
                bounds.origin.y + bounds.size.height * (1.0 - y.clamp(0.0, 1.0)),
            )
        })
        .collect()
}

/// Fills between a curve and the height `base`.
fn area(points: &[[f32; 2]], base: f32, color: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    let mut outline = points.to_vec();
    outline.extend([[last[0], base], [first[0], base]]);
    let mut path = PathBuilder::fill();
    path.add_polygon(&place(&outline, bounds), true);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

pub(super) fn paint(curves: &Curves, bounds: Bounds<Pixels>, window: &mut Window) {
    let colors = curves.colors;
    let hairline = px(1.0);
    for (freq, _) in FREQ_LINES {
        let x = bounds.origin.x + bounds.size.width * view::freq_to_x(freq) as f32;
        let line = Bounds::new(
            point(x, bounds.origin.y),
            size(hairline, bounds.size.height),
        );
        window.paint_quad(fill(line, colors.grid_step));
    }
    for (gain, _) in GAIN_LINES {
        let y = bounds.origin.y + bounds.size.height * (1.0 - view::gain_to_y(gain) as f32);
        let color = if gain == 0.0 {
            colors.grid_bar
        } else {
            colors.grid_step
        };
        let line = Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, hairline));
        window.paint_quad(fill(line, color));
    }
    let muted = colors.text_muted;
    area(
        &curves.before,
        0.0,
        muted.opacity(BEFORE_ALPHA),
        bounds,
        window,
    );
    line(
        &place(&curves.after, bounds),
        muted.opacity(AFTER_ALPHA),
        window,
    );
    let zero = view::gain_to_y(0.0) as f32;
    area(
        &curves.band,
        zero,
        curves.band_color.opacity(BAND_ALPHA),
        bounds,
        window,
    );
    for band in &curves.moves {
        paint_move(band, bounds, window);
    }
    if let Some(resting) = &curves.resting {
        line(
            &place(resting, bounds),
            colors.text.opacity(RESTING_ALPHA),
            window,
        );
    }
    if let Some(side) = &curves.side {
        line(&place(side, bounds), colors.clip_audio, window);
    }
    line(&place(&curves.live, bounds), colors.accent, window);
}

/// The bar a band may move along and a marker where it is.
fn paint_move(band: &Move, bounds: Bounds<Pixels>, window: &mut Window) {
    let x = bounds.origin.x + bounds.size.width * band.x;
    let y = |share: f32| bounds.origin.y + bounds.size.height * (1.0 - share);
    let (top, bottom) = (y(band.from.max(band.to)), y(band.from.min(band.to)));
    window.paint_quad(fill(
        Bounds::new(
            point(x - px(RANGE_WIDTH / 2.0), top),
            size(px(RANGE_WIDTH), bottom - top),
        ),
        band.color.opacity(RANGE_ALPHA),
    ));
    window.paint_quad(fill(
        Bounds::new(
            point(
                x - px(MARKER_WIDTH / 2.0),
                y(band.now) - px(MARKER_HEIGHT / 2.0),
            ),
            size(px(MARKER_WIDTH), px(MARKER_HEIGHT)),
        ),
        band.color,
    ));
}
