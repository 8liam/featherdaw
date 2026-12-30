//! Floating panel chrome and geometry limits.

use crate::fl_icon::FlIcon;

pub(super) const TITLE_PADDING: f32 = 6.0;
pub(super) const TITLE_GAP: f32 = 4.0;
pub(super) const TITLE_TEXT_SIZE: f32 = 12.0;
/// Empty drag area kept beside the window buttons when header controls fill the bar.
pub(super) const TITLE_DRAG_MIN: f32 = 48.0;
/// Most of the bar a title takes beside header controls.
pub(super) const TITLE_MAX_SHARE: f32 = 0.4;
pub(super) const BUTTON_SIZE: f32 = 16.0;
pub(super) const BUTTON_CORNER: f32 = 1.5;
pub(super) const GLYPH_SIZE: f32 = 12.0;
pub(super) const CORNER: f32 = 2.0;
/// Line around the panel.
pub(super) const BORDER: f32 = 1.0;
/// Minimize, maximize and close.
pub(super) const TITLE_BUTTONS: f32 = 3.0;
/// Square with the grip, at the bottom right.
pub(super) const RESIZE_SIZE: f32 = 14.0;
/// Squares in the other corners. They end before the close button.
pub(super) const CORNER_SIZE: f32 = 7.0;
/// Strip along an edge that resizes.
pub(super) const EDGE_SIZE: f32 = 4.0;
/// How far the pointer goes before a press becomes a drag.
pub(super) const DRAG_START: f32 = 3.0;
/// Line along an edge that sticks.
pub(super) const GUIDE_WIDTH: f32 = 2.0;
/// Outline of the half a panel would fill.
pub(super) const ZONE_BORDER: f32 = 2.0;
pub(super) const ZONE_FILL_OPACITY: f32 = 0.12;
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
