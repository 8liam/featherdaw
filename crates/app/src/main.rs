//! openstudio entry point.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod alloc_check;
mod audio;
mod components;
mod config;
mod keymap;
mod menus;
mod startup;
mod utils;

use std::time::Instant;

use tracing_subscriber::EnvFilter;

use utils::LaunchOptions;

fn init_logging() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(config::DEFAULT_LOG_FILTER))?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))
}

fn main() -> anyhow::Result<()> {
    let started = Instant::now();
    init_logging()?;
    let options = LaunchOptions::parse(std::env::args_os().skip(1))?;
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| startup::run(options, started, cx));
    Ok(())
}
