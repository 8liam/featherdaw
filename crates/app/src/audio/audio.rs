//! Starting and restarting the engine.

use gpui::App;
use studio_core::EngineCommand;
use studio_engine::{AudioEngine, EngineConfig, EngineError, EngineHandle};
use studio_project::AudioSettings;
use studio_state::AppState;

use super::config::OPEN_THREAD_NAME;
use super::types::{Audio, PendingAudio, Started};

/// Starts opening the output device for `settings` on its own thread.
pub(crate) fn open(settings: &AudioSettings) -> PendingAudio {
    let config = engine_config(settings);
    let thread_config = config.clone();
    std::thread::Builder::new()
        .name(OPEN_THREAD_NAME.to_owned())
        .spawn(move || AudioEngine::start(&thread_config))
        .map_or_else(
            |error| {
                tracing::warn!(%error, "opening audio on the main thread");
                PendingAudio::Inline(config)
            },
            PendingAudio::Opening,
        )
}

impl PendingAudio {
    /// Waits for the device. A panic while opening is passed on, as it
    /// would be had the device opened on this thread.
    fn wait(self) -> Started {
        match self {
            Self::Opening(thread) => thread
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Self::Inline(config) => AudioEngine::start(&config),
        }
    }
}

/// Creates the stores around a running engine, or without audio when the device
/// cannot be opened. Returns the error in that case. `pending` must have
/// been opened with `settings`.
pub(crate) fn init(
    settings: &AudioSettings,
    pending: PendingAudio,
    cx: &mut App,
) -> Option<EngineError> {
    let config = engine_config(settings);
    match pending.wait() {
        Ok((engine, handle)) => {
            let sample_rate = engine.sample_rate();
            let device_error = handle.device_error_flag();
            let device_name = engine.device_name().map(str::to_owned);
            AppState::init(cx, Some(Box::new(handle)));
            // Before any sample loads, so samples are decoded for this rate.
            AppState::global(cx).engine.clone().update(cx, |bridge, _| {
                bridge.set_sample_rate(sample_rate);
                bridge.set_device_error_flag(device_error);
                bridge.set_device_name(device_name);
            });
            tracing::info!(sample_rate, frames = config.buffer_frames, "audio started");
            cx.set_global(Audio {
                _engine: Some(engine),
                settings: settings.clone(),
            });
            None
        }
        Err(error) => {
            tracing::error!(%error, "running without audio");
            AppState::init(cx, None);
            cx.set_global(Audio {
                _engine: None,
                settings: settings.clone(),
            });
            Some(error)
        }
    }
}

/// Opens the device again, after a device error or a failed start.
pub(crate) fn restart(cx: &mut App) -> Result<(), EngineError> {
    let settings = settings(cx);
    let (engine, handle): (AudioEngine, EngineHandle) =
        AudioEngine::start(&engine_config(&settings))?;
    let sample_rate = engine.sample_rate();
    let device_error = handle.device_error_flag();
    let device_name = engine.device_name().map(str::to_owned);
    // The old stream stops when the global is replaced.
    cx.set_global(Audio {
        _engine: Some(engine),
        settings,
    });
    let app = AppState::global(cx);
    let bridge = app.engine.clone();
    let metronome = app.workspace.read(cx).metronome;
    bridge.update(cx, |bridge, cx| {
        bridge.replace_engine(Box::new(handle), cx);
        bridge.set_sample_rate(sample_rate);
        bridge.set_device_error_flag(device_error);
        bridge.set_device_name(device_name);
        bridge.send(EngineCommand::SetMetronome(metronome));
    });
    Ok(())
}

pub(crate) fn initialized(cx: &App) -> bool {
    cx.try_global::<Audio>().is_some()
}

pub(crate) fn settings(cx: &App) -> AudioSettings {
    cx.try_global::<Audio>()
        .map_or_else(AudioSettings::default, |audio| audio.settings.clone())
}

pub(crate) fn set_settings(settings: AudioSettings, cx: &mut App) {
    if initialized(cx) {
        cx.global_mut::<Audio>().settings = settings;
    }
}

fn engine_config(settings: &AudioSettings) -> EngineConfig {
    EngineConfig {
        preferred_sample_rate: settings.sample_rate,
        buffer_frames: settings.buffer_frames,
        device_name: settings.device_name.clone(),
    }
}
