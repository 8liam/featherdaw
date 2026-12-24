//! Step strip constants.

pub(super) const DEFAULT_HEIGHT: f32 = 72.0;
pub(super) const INSET: f32 = 3.0;
pub(super) const CORNER: f32 = 1.5;
/// Gap between step columns.
pub(super) const STEP_GAP: f32 = 2.0;
/// Every this many steps a beat line is drawn.
pub(super) const BEAT_STEPS: usize = 4;
/// Height of the accent and slide lane under the bars.
pub(super) const LANE_HEIGHT: f32 = 8.0;
/// Shortest bar, so a lit step at the lowest note still shows.
pub(super) const MIN_BAR: f32 = 3.0;
/// Opacity of steps past the pattern length.
pub(super) const INACTIVE_ALPHA: f32 = 0.35;
/// Size of an accent dot.
pub(super) const DOT: f32 = 4.0;
pub(super) const TIE_HEIGHT: f32 = 2.0;
