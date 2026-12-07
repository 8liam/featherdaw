//! openstudio entry point.

mod alloc_check;
mod components;
mod config;
mod keymap;
mod menus;

use gpui::{AppContext as _, TaskExt as _};
use tracing_subscriber::EnvFilter;

use components::workspace::Workspace;

fn init_logging() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(config::DEFAULT_LOG_FILTER))?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))
}

fn main() -> anyhow::Result<()> {
    init_logging()?;
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_state::AppState::init(cx, None);
            cx.bind_keys(keymap::key_bindings());
            menus::install(cx);
            gpui::open_window(config::window_options(cx), cx, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    Ok(())
}
