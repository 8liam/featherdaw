//! Rotary control dimensions and gesture response.

pub(crate) const DRAG_GAIN: f32 = 0.0075;
pub(crate) const FINE_GAIN: f32 = DRAG_GAIN / 10.0;
pub(crate) const DETENT: f32 = 0.025;
pub(crate) const WHEEL_STEP: f32 = 0.025;
/// Tab reaches controls in the order they are drawn.
pub(crate) const TAB_INDEX: isize = 0;
pub(super) const ARC_START: f32 = 2.3561945;
pub(super) const ARC_SWEEP: f32 = 4.712389;
pub(super) const ARC_SEGMENTS: u32 = 32;
pub(super) const ARC_WIDTH: f32 = 2.0;
pub(super) const ARC_RADIUS: f32 = 9.0 / 22.0;
pub(super) const POINTER_START: f32 = 2.0 / 9.0;
pub(super) const POINTER_END: f32 = 6.6 / 9.0;
pub(super) const FACE_RADIUS: f32 = 6.8 / 22.0;
pub(super) const POINTER_WIDTH: f32 = 1.8;
/// Diameter of a compact knob, small enough for a 20 px panel title bar.
pub(super) const COMPACT_DIAMETER: f32 = 16.0;
