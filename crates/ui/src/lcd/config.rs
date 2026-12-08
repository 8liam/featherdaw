//! Display layout and drag scale.

pub(super) const CELL_WIDTH: f32 = 9.0;
pub(super) const HEIGHT: f32 = 26.0;
pub(super) const PADDING: f32 = 6.0;
pub(super) const CORNER: f32 = 3.0;
pub(super) const DIGIT_SIZE: f32 = 15.0;
pub(super) const EDGE: f32 = 0.33;
pub(super) const DRAG_STEP: f32 = 5.0;
#[cfg(target_os = "macos")]
pub(super) const FONT: &str = "Menlo";
#[cfg(target_os = "windows")]
pub(super) const FONT: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) const FONT: &str = "DejaVu Sans Mono";
