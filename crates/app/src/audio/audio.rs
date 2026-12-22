//! Opening, closing and replacing the output stream.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{App, Task};
use studio_core::EngineCommand;
use studio_engine::{
    AudioEngine, CpalBackend, EngineConfig, EngineError, OutputBackend, Started, panic_message,
};
use studio_project::AudioSettings;
use studio_state::{AppState, ResumePoint};

use super::config::OPEN_THREAD_NAME;
use super::monitor::{MonitorOpener, open_monitor};
use super::types::{Audio, Opened, PendingAudio};

/// Starts opening the output device for `settings` on its own thread.
pub(crate) fn open(settings: &AudioSettings) -> PendingAudio {
    let config = engine_config(settings);
    let thread_config = config.clone();
    std::thread::Builder::new()
        .name(OPEN_THREAD_NAME.to_owned())
        .spawn(move || start(&CpalBackend, &thread_config))
        .map_or_else(
            |error| {
                tracing::warn!(%error, "opening audio on the main thread");
                PendingAudio::Inline(config)
            },
            PendingAudio::Opening,
        )
}

/// Opens the device, or the default one in its place. A panic in the audio
/// system's code becomes an error, so the app runs on without audio.
fn start(backend: &dyn OutputBackend, config: &EngineConfig) -> Opened {
    catch_unwind(AssertUnwindSafe(|| {
        AudioEngine::start_or_fall_back(backend, config)
    }))
    .unwrap_or_else(|panic| Err(EngineError::Panicked(panic_message(panic.as_ref()))))
}

impl PendingAudio {
    /// Waits for the device.
    fn wait(self) -> Opened {
        match self {
            Self::Opening(thread) => thread
                .join()
                .unwrap_or_else(|panic| Err(EngineError::Panicked(panic_message(panic.as_ref())))),
            Self::Inline(config) => start(&CpalBackend, &config),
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
    let monitor: MonitorOpener = Arc::new(open_monitor);
    init_with(settings, pending.wait(), Arc::new(CpalBackend), monitor, cx)
}

/// `init` with an engine opened on `backend`, which later opens use too.
pub(crate) fn init_with(
    settings: &AudioSettings,
    opened: Opened,
    backend: Arc<dyn OutputBackend>,
    monitor: MonitorOpener,
    cx: &mut App,
) -> Option<EngineError> {
    cx.set_global(Audio {
        engine: None,
        settings: settings.clone(),
        backend,
        monitor,
    });
    match opened {
        Ok(Started {
            engine,
            handle,
            missing_device,
        }) => {
            let signals = handle.signals();
            AppState::init(cx, Some(Box::new(handle)));
            // Before any sample loads, so samples are decoded for this rate.
            describe(&engine, missing_device, signals, cx);
            tracing::info!(
                sample_rate = engine.sample_rate(),
                frames = settings.buffer_frames,
                "audio started"
            );
            cx.global_mut::<Audio>().engine = Some(engine);
            None
        }
        Err(error) => {
            tracing::error!(%error, "running without audio");
            AppState::init(cx, None);
            Some(error)
        }
    }
}

/// Tells the bridge what it cannot see through `EngineControl`.
fn describe(
    engine: &AudioEngine,
    missing_device: Option<String>,
    signals: Arc<studio_engine::StreamSignals>,
    cx: &mut App,
) {
    let bridge = AppState::global(cx).engine.clone();
    bridge.update(cx, |bridge, _| {
        bridge.set_sample_rate(engine.sample_rate());
        bridge.set_stream_signals(signals);
        bridge.set_device_name(engine.device_name().map(str::to_owned));
        bridge.set_missing_device(missing_device);
    });
}

/// Closes the output stream, if one is open, and returns where playback was.
/// The app runs silently until `attach`.
pub(crate) fn suspend(cx: &mut App) -> ResumePoint {
    let bridge = AppState::global(cx).engine.clone();
    let point = bridge.update(cx, |bridge, cx| bridge.detach_engine(cx));
    // Hosted plugins in the renderer are torn down here, on the UI thread.
    let engine = cx.global_mut::<Audio>().engine.take();
    drop(engine);
    point
}

/// Opens the device from the settings, blocking until it runs. Call
/// `suspend` first: some systems let one stream at a time use a device.
pub(crate) fn open_now(cx: &App) -> Opened {
    let audio = cx.global::<Audio>();
    start(audio.backend.as_ref(), &engine_config(&audio.settings))
}

/// `open_now` off the UI thread, which a failing device can block for
/// seconds. `follow_rate` keeps the rate the device runs at now.
pub(crate) fn open_in_background(follow_rate: bool, cx: &App) -> Task<Opened> {
    let audio = cx.global::<Audio>();
    let backend = Arc::clone(&audio.backend);
    let config = EngineConfig {
        follow_device_rate: follow_rate,
        ..engine_config(&audio.settings)
    };
    cx.background_executor()
        .spawn(async move { start(backend.as_ref(), &config) })
}

/// Lists the output devices, the system default marked, off the UI thread.
pub(crate) fn list_devices(cx: &App) -> Task<Vec<studio_engine::DeviceInfo>> {
    let backend = Arc::clone(&cx.global::<Audio>().backend);
    cx.background_executor()
        .spawn(async move { backend.devices().unwrap_or_default() })
}

/// Puts a newly opened engine to work and moves its playhead to `point`.
/// Processors are prepared again, and samples decoded again when the rate
/// changed.
pub(crate) fn attach(started: Started, point: ResumePoint, cx: &mut App) {
    let Started {
        engine,
        handle,
        missing_device,
    } = started;
    let app = AppState::global(cx);
    let bridge = app.engine.clone();
    let samples = app.samples.clone();
    let metronome = app.workspace.read(cx).metronome;
    let signals = handle.signals();
    let old_rate = bridge.read(cx).sample_rate();
    bridge.update(cx, |bridge, cx| {
        bridge.replace_engine(Box::new(handle), cx);
    });
    describe(&engine, missing_device, signals, cx);
    bridge.update(cx, |bridge, _| {
        bridge.send(EngineCommand::SetMetronome(metronome));
        bridge.resume_at(point);
    });
    if engine.sample_rate() != old_rate {
        samples.update(cx, |samples, cx| samples.redecode(cx));
    }
    cx.global_mut::<Audio>().engine = Some(engine);
}

pub(crate) fn initialized(cx: &App) -> bool {
    cx.try_global::<Audio>().is_some()
}

/// Whether an output stream is open.
pub(crate) fn running(cx: &App) -> bool {
    cx.try_global::<Audio>()
        .is_some_and(|audio| audio.engine.is_some())
}

/// Opens the live input for monitoring.
pub(crate) fn monitor_opener(cx: &App) -> MonitorOpener {
    cx.try_global::<Audio>().map_or_else(
        || Arc::new(open_monitor) as _,
        |audio| audio.monitor.clone(),
    )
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
        follow_device_rate: false,
    }
}
