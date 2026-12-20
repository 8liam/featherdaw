//! Display layout and drag scale.

pub(super) const CELL_WIDTH: f32 = 9.0;
pub(super) const HEIGHT: f32 = 26.0;
/// Outline width, counted in the minimum width so two digits never widen it.
pub(super) const BORDER: f32 = 1.0;
pub(super) const PADDING: f32 = 6.0;
pub(super) const CORNER: f32 = 3.0;
pub(super) const DIGIT_SIZE: f32 = 15.0;
/// Compact face that fits a 20 px panel title bar.
pub(super) const COMPACT_CELL_WIDTH: f32 = 7.0;
pub(super) const COMPACT_HEIGHT: f32 = 16.0;
pub(super) const COMPACT_PADDING: f32 = 3.0;
pub(super) const COMPACT_CORNER: f32 = 2.0;
pub(super) const COMPACT_DIGIT_SIZE: f32 = 11.0;
pub(super) const EDGE: f32 = 0.33;
pub(super) const DRAG_STEP: f32 = 5.0;
#[cfg(target_os = "macos")]
pub(super) const FONT: &str = "Menlo";
#[cfg(target_os = "windows")]
pub(super) const FONT: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) const FONT: &str = "DejaVu Sans Mono";
