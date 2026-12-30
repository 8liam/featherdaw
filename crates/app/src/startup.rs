//! Brings up the stores, the audio engine, the keymap and the main window.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, AppContext as _, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use studio_project::{AppSettings, load_settings};
use studio_state::{AppState, ProjectStore};

use crate::autosave::Autosave;
use crate::components::workspace::{Launch, Workspace};
use crate::plugins::PluginLibrary;
use crate::utils::LaunchOptions;
use crate::{audio, config, keymap, menus};

/// A centered window of the default size.
fn window_options(cx: &App) -> WindowOptions {
    let bounds = size(px(config::WINDOW_WIDTH), px(config::WINDOW_HEIGHT));
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, bounds, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(config::APP_TITLE.into()),
            ..TitlebarOptions::default()
        }),
        #[cfg(target_os = "linux")]
        app_id: Some(config::APP_ID.into()),
        ..WindowOptions::default()
    }
}

/// Work started before the gpui application, so it overlaps the window
/// system's startup.
pub(crate) struct Preload {
    settings: AppSettings,
    audio: audio::PendingAudio,
}

impl Preload {
    /// Reads the settings and starts opening the output device.
    pub(crate) fn begin() -> Self {
        let settings = load_settings().unwrap_or_else(|error| {
            tracing::warn!(%error, "using default settings");
            AppSettings::default()
        });
        let audio = audio::open(&settings.audio);
        Self { settings, audio }
    }
}

/// Runs once inside the gpui application.
pub(crate) fn run(options: LaunchOptions, preload: Preload, started: Instant, cx: &mut App) {
    gpui::init(cx);
    studio_ui::init(cx);
    let Preload {
        settings,
        audio: pending_audio,
    } = preload;
    studio_ui::set_theme(settings.theme, cx);
    let autosave = studio_utils::paths::config_dir()
        .map_err(anyhow::Error::from)
        .and_then(|config| Autosave::start(&config, cx))
        .map_err(|error| tracing::warn!(%error, "could not start autosave"))
        .ok();
    let audio_error = audio::init(&settings.audio, pending_audio, cx);
    PluginLibrary::init(settings.sandbox_plugins, cx);
    studio_state::set_link_dialog(studio_panels::link_dialog::open_link, cx);
    AppState::global(cx)
        .project
        .clone()
        .update(cx, ProjectStore::load_starter_kit);
    #[cfg(unix)]
    crate::control_server::start(cx);
    cx.bind_keys(keymap::key_bindings());
    menus::install(&settings.recent_files, cx);
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    let launch = Launch {
        options,
        started,
        settings,
        audio_error,
        midi: Rc::new(audio::midi::Midir),
        autosave,
    };
    gpui::open_window(window_options(cx), cx, |window, cx| {
        let workspace = cx.new(|cx| {
            let mut workspace = Workspace::new(launch, window, cx);
            workspace.hear_plugin_windows(cx);
            workspace
        });
        studio_ui::TooltipHost::mount(workspace, window, cx)
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}
