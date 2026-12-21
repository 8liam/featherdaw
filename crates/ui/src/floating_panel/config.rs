//! Floating panel chrome and geometry limits.

use crate::fl_icon::FlIcon;

pub(super) const TITLE_HEIGHT: f32 = 20.0;
pub(super) const TITLE_PADDING: f32 = 3.0;
pub(super) const TITLE_GAP: f32 = 4.0;
pub(super) const TITLE_TEXT_SIZE: f32 = 12.0;
/// Drag area kept beside the window buttons when header controls fill the bar.
pub(super) const TITLE_DRAG_MIN: f32 = 48.0;
pub(super) const BUTTON_SIZE: f32 = 16.0;
pub(super) const BUTTON_CORNER: f32 = 2.0;
pub(super) const GLYPH_SIZE: f32 = 12.0;
pub(super) const CORNER: f32 = 3.0;
pub(super) const RESIZE_SIZE: f32 = 14.0;
pub(super) const MIN_WIDTH: f32 = 240.0;
pub(super) const MIN_HEIGHT: f32 = 120.0;
pub(super) const GRIP_STROKE: f32 = 1.0;
pub(super) const GRIP_INSET: f32 = 3.0;
/// Id, glyph and spoken name of a title bar button.
pub(super) type TitleButton = (&'static str, FlIcon, &'static str);
pub(super) const MENU: TitleButton = ("panel-menu", FlIcon::MenuTriangle, "Panel menu");
pub(super) const MINIMIZE: TitleButton = ("panel-minimize", FlIcon::Minimize, "Minimize panel");
pub(super) const MAXIMIZE: TitleButton = ("panel-maximize", FlIcon::Maximize, "Maximize panel");
pub(super) const CLOSE: TitleButton = ("panel-close", FlIcon::Close, "Close panel");
