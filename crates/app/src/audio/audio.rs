//! Starting and restarting the engine.

use gpui::App;
use studio_core::EngineCommand;
use studio_engine::{AudioEngine, EngineConfig, EngineError, EngineHandle};
use studio_project::AudioSettings;
use studio_state::AppState;

use super::types::Audio;

/// Creates the stores around a running engine, or without audio when the device
/// cannot be opened. Returns the error in that case.
pub(crate) fn init(settings: &AudioSettings, cx: &mut App) -> Option<EngineError> {
    let config = EngineConfig {
        preferred_sample_rate: settings.sample_rate,
        buffer_frames: settings.buffer_frames,
        device_name: settings.device_name.clone(),
    };
    match AudioEngine::start(&config) {
        Ok((engine, handle)) => {
            let sample_rate = engine.sample_rate();
            let device_error = handle.device_error_flag();
            AppState::init(cx, Some(Box::new(handle)));
            // Before any sample loads, so samples are decoded for this rate.
            AppState::global(cx).engine.clone().update(cx, |bridge, _| {
                bridge.set_sample_rate(sample_rate);
                bridge.set_device_error_flag(device_error);
            });
            tracing::info!(sample_rate, frames = config.buffer_frames, "audio started");
            cx.set_global(Audio {
                _engine: Some(engine),
                config,
            });
            None
        }
        Err(error) => {
            tracing::error!(%error, "running without audio");
            AppState::init(cx, None);
            cx.set_global(Audio {
                _engine: None,
                config,
            });
            Some(error)
        }
    }
}

/// Opens the device again, after a device error or a failed start.
pub(crate) fn restart(cx: &mut App) -> Result<(), EngineError> {
    let config = cx
        .try_global::<Audio>()
        .map_or_else(EngineConfig::default, |audio| audio.config.clone());
    let (engine, handle): (AudioEngine, EngineHandle) = AudioEngine::start(&config)?;
    let sample_rate = engine.sample_rate();
    let device_error = handle.device_error_flag();
    // The old stream stops when the global is replaced.
    cx.set_global(Audio {
        _engine: Some(engine),
        config,
    });
    let app = AppState::global(cx);
    let bridge = app.engine.clone();
    let metronome = app.workspace.read(cx).metronome;
    bridge.update(cx, |bridge, cx| {
        bridge.replace_engine(Box::new(handle), cx);
        bridge.set_sample_rate(sample_rate);
        bridge.set_device_error_flag(device_error);
        bridge.send(EngineCommand::SetMetronome(metronome));
    });
    Ok(())
}
