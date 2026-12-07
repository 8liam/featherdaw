//! Opens the Playlist on its own with demo state.

use gpui::{AppContext as _, TaskExt as _};
use studio_editors::Playlist;

fn main() {
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_state::AppState::init_demo(cx);
            gpui::open_window(gpui::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Playlist::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
