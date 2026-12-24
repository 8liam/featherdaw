//! Curve view constants.

pub(super) const DEFAULT_HEIGHT: f32 = 56.0;
pub(super) const LINE_WIDTH: f32 = 1.5;
pub(super) const INSET: f32 = 3.0;
pub(super) const CORNER: f32 = 1.5;
/// Opacity of the area under the line.
pub(super) const FILL_ALPHA: f32 = 0.18;
/// Horizontal guide lines of the default grid.
pub(super) const GUIDES: usize = 3;
pub(super) const GUIDE_WIDTH: f32 = 1.0;
/// Opacity of the backdrop area.
pub(super) const BACKDROP_ALPHA: f32 = 0.22;
/// Opacity of the diagonal guide.
pub(super) const DIAGONAL_ALPHA: f32 = 0.6;
/// Radius of the live marker dot and of its halo.
pub(super) const MARKER_RADIUS: f32 = 3.0;
pub(super) const MARKER_HALO: f32 = 5.5;
/// Opacity of the marker's halo.
pub(super) const MARKER_HALO_ALPHA: f32 = 0.3;
/// Sides of the polygon a marker dot is drawn as.
pub(super) const MARKER_SIDES: usize = 16;
/// Width of the playhead line.
pub(super) const PLAYHEAD_WIDTH: f32 = 1.5;
/// How far from a draggable point, in pixels, a press still grabs it.
pub(super) const HANDLE_HIT: f32 = 8.0;
/// Radius of a draggable point, and of the one under drag.
pub(super) const HANDLE_RADIUS: f32 = 3.5;
pub(super) const HANDLE_ACTIVE_RADIUS: f32 = 5.0;
