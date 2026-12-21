//! Scales glyph shapes to their bounds and builds paths.

use gpui::{Bounds, Hsla, Path, PathBuilder, Pixels, Point, Window, point, px};

use super::config::*;
use super::types::{FlIcon, GridPoint, Ink, Shape};

/// Paints `icon` centered in `bounds`.
pub(super) fn paint(icon: FlIcon, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    for path in paths(icon, bounds).into_iter().flatten() {
        window.paint_path(path, color);
    }
}

/// One built path per shape; `None` where the path could not be built.
pub(super) fn paths(icon: FlIcon, bounds: Bounds<Pixels>) -> Vec<Option<Path>> {
    let grid = Grid::new(bounds);
    icon.shapes()
        .iter()
        .map(|shape| build(*shape, &grid).build().ok())
        .collect()
}

struct Grid {
    origin: Point<Pixels>,
    scale: f32,
}

impl Grid {
    fn new(bounds: Bounds<Pixels>) -> Self {
        let side = bounds.size.width.min(bounds.size.height);
        let inset = (bounds.size - gpui::size(side, side)) / 2.0;
        Self {
            origin: bounds.origin + point(inset.width, inset.height),
            scale: f32::from(side) / GRID,
        }
    }

    fn at(&self, [x, y]: GridPoint) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }

    fn stroke(&self) -> PathBuilder {
        PathBuilder::stroke(px((STROKE * self.scale).max(MIN_STROKE_PX)))
    }

    fn builder(&self, ink: Ink) -> PathBuilder {
        match ink {
            Ink::Stroke => self.stroke(),
            Ink::Fill => PathBuilder::fill(),
        }
    }

    fn polygon(&self, ink: Ink, points: &[Point<Pixels>], closed: bool) -> PathBuilder {
        let mut path = self.builder(ink);
        path.add_polygon(points, closed);
        path
    }

    /// Points along an arc, clockwise from `from` to `to` degrees.
    fn arc(&self, center: GridPoint, radius: f32, from: f32, to: f32) -> Vec<Point<Pixels>> {
        let sweep = to - from;
        let segments = (CIRCLE_SEGMENTS * sweep.abs() / 360.0).ceil().max(1.0) as u32;
        (0..=segments)
            .map(|step| {
                let angle = (from + sweep * step as f32 / segments as f32).to_radians();
                self.at([
                    center[0] + radius * angle.cos(),
                    center[1] + radius * angle.sin(),
                ])
            })
            .collect()
    }
}

fn build(shape: Shape, grid: &Grid) -> PathBuilder {
    let scaled = |points: &[GridPoint]| points.iter().map(|p| grid.at(*p)).collect::<Vec<_>>();
    match shape {
        Shape::Line(points) => grid.polygon(Ink::Stroke, &scaled(points), false),
        Shape::Polygon(points, ink) => grid.polygon(ink, &scaled(points), true),
        Shape::Dashed(points) => {
            let dash = px(DASH * grid.scale);
            let mut path = grid.stroke().dash_array(&[dash, dash]);
            path.add_polygon(&scaled(points), true);
            path
        }
        Shape::Rect([left, top], [right, bottom], ink) => grid.polygon(
            ink,
            &scaled(&[[left, top], [right, top], [right, bottom], [left, bottom]]),
            true,
        ),
        Shape::Circle(center, radius, ink) => {
            let mut points = grid.arc(center, radius, 0.0, 360.0);
            points.pop();
            grid.polygon(ink, &points, true)
        }
        Shape::Arc(center, radius, from, to) => {
            grid.polygon(Ink::Stroke, &grid.arc(center, radius, from, to), false)
        }
    }
}

impl FlIcon {
    /// Paints the glyph centered in `bounds` from inside a canvas.
    pub fn paint(self, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
        paint(self, bounds, color, window);
    }

    /// The glyph a channel or playlist track icon draws.
    pub const fn for_channel_icon(icon: studio_core::ChannelIcon) -> Self {
        use studio_core::ChannelIcon;
        match icon {
            ChannelIcon::Keys => Self::PianoRoll,
            ChannelIcon::Sample => Self::Sample,
            ChannelIcon::Drums => Self::Metronome,
            ChannelIcon::Synth => Self::Plug,
            ChannelIcon::Voice => Self::ArmRecord,
            ChannelIcon::Fx => Self::FxSlot,
            ChannelIcon::Steps => Self::StepGrid,
            ChannelIcon::Star => Self::Star,
        }
    }
}

/// Icon menu choices for channels and playlist tracks, with their names.
/// "None" goes back to the default glyph.
pub const CHANNEL_ICON_CHOICES: [(&str, Option<studio_core::ChannelIcon>); 9] = [
    ("None", None),
    ("Keys", Some(studio_core::ChannelIcon::Keys)),
    ("Sample", Some(studio_core::ChannelIcon::Sample)),
    ("Drums", Some(studio_core::ChannelIcon::Drums)),
    ("Synth", Some(studio_core::ChannelIcon::Synth)),
    ("Voice", Some(studio_core::ChannelIcon::Voice)),
    ("FX", Some(studio_core::ChannelIcon::Fx)),
    ("Steps", Some(studio_core::ChannelIcon::Steps)),
    ("Star", Some(studio_core::ChannelIcon::Star)),
];
