//! App window and logging constants.

use gpui::{App, TitlebarOptions, WindowBounds, WindowOptions, px, size};

/// Window title.
pub(crate) const APP_TITLE: &str = "openstudio";
/// Used when `RUST_LOG` is not set.
pub(crate) const DEFAULT_LOG_FILTER: &str = "info";
const WINDOW_WIDTH: f32 = 1440.0;
const WINDOW_HEIGHT: f32 = 900.0;

/// A centered window of the default size.
pub(crate) fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)),
            cx,
        )),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_TITLE.into()),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    }
}
