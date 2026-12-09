//! Envelope editor labels, sizes and gesture response.

use studio_core::CurveShape;

pub(super) const WIDTH: f32 = 640.0;
pub(super) const CANVAS_HEIGHT: f32 = 240.0;
/// Shortest stretch of time shown, in bars.
pub(super) const MIN_BARS: u64 = 4;
/// Room shown after the last point, as a share of its time.
pub(super) const TAIL_SHARE: f64 = 0.25;
/// Clicks this close to a point, in pixels, grab it.
pub(super) const HIT_RADIUS: f32 = 7.0;
/// Size of a drawn point.
pub(super) const POINT_SIZE: f32 = 7.0;
/// Size of a drawn tension handle.
pub(super) const HANDLE_SIZE: f32 = 6.0;
/// Width of the envelope line.
pub(super) const LINE_WIDTH: f32 = 2.0;
/// Horizontal distance between line samples, in pixels.
pub(super) const LINE_STEP: f32 = 2.0;
/// Tension change per pixel of vertical drag.
pub(super) const TENSION_PER_PIXEL: f32 = 0.01;
/// Opacity of beat lines.
pub(super) const GRID_ALPHA: f32 = 0.5;

pub(super) const CANVAS_ID: &str = "automation-canvas";
pub(super) const SHAPE_ID: &str = "automation-shape";
pub(super) const REMOVED: &str = "This automation clip was deleted.";
pub(super) const HELP: &str = "Click to add a point and drag to move it. Right-click a point to \
delete it. Drag a round handle up or down to bend its segment. Hold Opt to move off the grid.";
pub(super) const SHAPE_LABEL: &str = "Segment";
pub(super) const NO_SELECTION: &str = "Select a point to set the shape of the segment after it.";

/// Shape buttons in display order.
pub(super) const SHAPES: [(CurveShape, &str); 4] = [
    (CurveShape::Single, "Curve"),
    (CurveShape::Hold, "Hold"),
    (CurveShape::Smooth, "Smooth"),
    (CurveShape::Stairs, "Stairs"),
];
