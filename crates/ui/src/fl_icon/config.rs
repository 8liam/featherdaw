//! Glyph grid, stroke and element defaults.

/// Glyph data is drawn on a square grid this many units wide.
pub(super) const GRID: f32 = 16.0;
/// Stroke width in grid units.
pub(super) const STROKE: f32 = 1.5;
/// Thinnest stroke in pixels, so small glyphs stay visible.
pub(super) const MIN_STROKE_PX: f32 = 1.0;
/// Straight segments per full circle.
pub(super) const CIRCLE_SEGMENTS: f32 = 32.0;
/// Dash and gap length of dashed outlines, in grid units.
pub(super) const DASH: f32 = 1.75;
/// Element size when the caller sets none.
pub(super) const DEFAULT_SIZE: f32 = 16.0;
/// Glyph placements whose built paths are kept between frames.
pub(super) const MAX_BUILT_GLYPHS: usize = 1024;
