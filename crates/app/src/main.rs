//! FeatherDAW entry point.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod alloc_check;
mod audio;
mod audio_to_midi;
mod autosave;
mod bounce;
mod commands;
mod components;
mod config;
#[cfg(unix)]
mod control_server;
mod keymap;
mod menus;
mod plugins;
mod project_files;
mod startup;
mod utils;

use std::ffi::OsString;
use std::process::ExitCode;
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

fn main() -> anyhow::Result<ExitCode> {
    let started = Instant::now();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // A plugin scan child: scan one file and exit, no window.
    if let Some(code) = studio_hosting::run_scan_child(&args) {
        return Ok(code);
    }
    init_logging()?;
    // A sandboxed plugin's process: host it until the app is done with it.
    if let Some(code) = studio_hosting::run_sandbox_helper(&args) {
        return Ok(code);
    }
    let options = LaunchOptions::parse(args)?;
    let preload = startup::Preload::begin();
    gpui::application()
        .with_assets(studio_ui::Assets)
        .run(move |cx| startup::run(options, preload, started, cx));
    Ok(ExitCode::SUCCESS)
}
