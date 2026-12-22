//! The running engine: a stream of some backend feeding from a `Renderer`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::cpal_driver::CpalBackend;
use super::signals::{StreamSignals, panic_message};
use super::types::{OutputBackend, OutputStream, StreamCallbacks, StreamFormat};
use crate::config::{DRIVER_SCRATCH_FRAMES, MAX_BLOCK_FRAMES, OUTPUT_CHANNELS};
use crate::error::EngineError;
use crate::handle::EngineHandle;
use crate::renderer::Renderer;
use crate::types::{DeviceInfo, EngineConfig};

/// A running output stream. Dropping it stops audio.
pub struct AudioEngine {
    stream: Option<OutputStream>,
    /// Where the callback parks the renderer when the stream lets go of it.
    renderer: Home<Renderer>,
    sample_rate: u32,
    device_name: Option<String>,
}

/// What [`AudioEngine::start_or_fall_back`] opened.
pub struct Started {
    /// The running stream.
    pub engine: AudioEngine,
    /// Its UI end.
    pub handle: EngineHandle,
    /// The device asked for, when it could not be opened and the system
    /// default plays instead.
    pub missing_device: Option<String>,
}

/// Shared slot a [`ReturnOnDrop`] parks its value in.
type Home<T> = Arc<Mutex<Option<T>>>;

/// Owns a value on another thread and hands it back through `home` when
/// dropped, so the owner of `home` can drop it on its own thread. Some
/// backends, such as ALSA, drop the stream callback on their worker thread;
/// the renderer holds hosted plugins that must be torn down on the UI thread.
/// The lock is only taken in `Drop`, never while rendering.
struct ReturnOnDrop<T> {
    value: Option<T>,
    home: Home<T>,
}

impl<T> ReturnOnDrop<T> {
    fn new(value: T) -> (Self, Home<T>) {
        let home = Arc::new(Mutex::new(None));
        let owner = Self {
            value: Some(value),
            home: Arc::clone(&home),
        };
        (owner, home)
    }

    fn get_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }
}

impl<T> Drop for ReturnOnDrop<T> {
    fn drop(&mut self) {
        if let Some(value) = self.value.take() {
            *self.home.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
        }
    }
}

/// Takes the value a [`ReturnOnDrop`] parked, if it was dropped.
fn take_home<T>(home: &Home<T>) -> Option<T> {
    home.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Everything the audio callback owns.
struct Callback {
    renderer: ReturnOnDrop<Renderer>,
    scratch: Vec<f32>,
    channels: usize,
    sample_rate: u32,
    signals: Arc<StreamSignals>,
    /// The renderer panicked. Its state cannot be trusted, so it is never
    /// called again and the stream plays silence until it is replaced.
    failed: bool,
}

impl Callback {
    fn fill(&mut self, out: &mut [f32], playback: Instant) {
        let Some(renderer) = self.renderer.get_mut().filter(|_| !self.failed) else {
            out.fill(0.0);
            return;
        };
        let (scratch, channels, sample_rate) = (&mut self.scratch, self.channels, self.sample_rate);
        // An unwind must not cross into the audio system, which would abort
        // the app. Nothing here is used again after one.
        let rendered = catch_unwind(AssertUnwindSafe(|| {
            guarded(|| write_output(renderer, scratch, channels, out, playback, sample_rate));
        }));
        if let Err(payload) = rendered {
            self.failed = true;
            out.fill(0.0);
            self.signals.panicked(payload);
        }
    }
}

impl AudioEngine {
    /// Opens the output device through cpal and starts rendering.
    pub fn start(config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError> {
        Self::start_on(&CpalBackend, config)
    }

    /// Opens the output device through `backend` and starts rendering.
    pub fn start_on(
        backend: &dyn OutputBackend,
        config: &EngineConfig,
    ) -> Result<(AudioEngine, EngineHandle), EngineError> {
        let mut connected = None;
        let stream = backend.open(
            config,
            Box::new(|format: &StreamFormat| {
                let (renderer, handle) = Renderer::new(format.sample_rate, MAX_BLOCK_FRAMES);
                let (renderer, home) = ReturnOnDrop::new(renderer);
                let signals = handle.signals();
                let mut callback = Callback {
                    renderer,
                    scratch: vec![0.0; DRIVER_SCRATCH_FRAMES * OUTPUT_CHANNELS],
                    channels: format.channels.max(1),
                    sample_rate: format.sample_rate,
                    signals: Arc::clone(&signals),
                    failed: false,
                };
                connected = Some((home, handle, format.clone()));
                StreamCallbacks {
                    render: Box::new(move |out, playback| callback.fill(out, playback)),
                    event: Box::new(move |event| signals.report(event)),
                }
            }),
        )?;
        let Some((renderer, handle, format)) = connected else {
            return Err(EngineError::NoDevice);
        };
        Ok((
            AudioEngine {
                stream: Some(stream),
                renderer,
                sample_rate: format.sample_rate,
                device_name: format.device_name,
            },
            handle,
        ))
    }

    /// Starts on the device `config` names, or on the system default when
    /// that one cannot be opened.
    pub fn start_or_fall_back(
        backend: &dyn OutputBackend,
        config: &EngineConfig,
    ) -> Result<Started, EngineError> {
        let (missing_device, (engine, handle)) = match Self::start_on(backend, config) {
            Ok(started) => (None, started),
            Err(error) if config.device_name.is_some() => {
                tracing::warn!(%error, "falling back to the default output device");
                let default = EngineConfig {
                    device_name: None,
                    ..config.clone()
                };
                (
                    config.device_name.clone(),
                    Self::start_on(backend, &default)?,
                )
            }
            Err(error) => return Err(error),
        };
        Ok(Started {
            engine,
            handle,
            missing_device,
        })
    }

    /// Rate the stream runs at.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Name of the device the stream plays on, when it reports one.
    pub fn device_name(&self) -> Option<&str> {
        self.device_name.as_deref()
    }

    /// The available output devices.
    pub fn output_devices() -> Result<Vec<DeviceInfo>, EngineError> {
        CpalBackend.devices()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        // Stops the stream; every backend has dropped the callback, and with
        // it parked the renderer, once this returns.
        drop(self.stream.take());
        match take_home(&self.renderer) {
            // Hosted plugins in the rack and in held garbage shut down here,
            // on the thread that owns the engine. One that panicked while
            // rendering may panic again; that must not take the app down.
            Some(renderer) => {
                if let Err(panic) = catch_unwind(AssertUnwindSafe(|| drop(renderer))) {
                    let message = panic_message(panic.as_ref());
                    tracing::error!(message, "the renderer panicked while shutting down");
                }
            }
            None => tracing::warn!("the audio callback was not dropped with its stream"),
        }
    }
}

/// Aborts on any allocation when the `alloc-check` feature is on. The process
/// needs `assert_no_alloc::AllocDisabler` as its global allocator.
#[cfg(feature = "alloc-check")]
fn guarded(callback: impl FnOnce()) {
    assert_no_alloc::assert_no_alloc(callback);
}

#[cfg(not(feature = "alloc-check"))]
fn guarded(callback: impl FnOnce()) {
    callback();
}

/// Fills a device buffer of any channel count. Runs on the audio thread.
fn write_output(
    renderer: &mut Renderer,
    scratch: &mut [f32],
    channels: usize,
    out: &mut [f32],
    mut playback: Instant,
    sample_rate: u32,
) {
    if channels == OUTPUT_CHANNELS {
        renderer.render_at(out, playback);
        return;
    }
    let scratch_frames = scratch.len() / OUTPUT_CHANNELS;
    for part in out.chunks_mut(scratch_frames * channels) {
        let frames = part.len() / channels;
        let stereo = &mut scratch[..frames * OUTPUT_CHANNELS];
        renderer.render_at(stereo, playback);
        playback += Duration::from_secs_f64(frames as f64 / f64::from(sample_rate));
        spread(stereo, channels, part);
    }
}

/// Copies stereo into the first two channels and silences the rest. A mono
/// device gets the average.
fn spread(stereo: &[f32], channels: usize, out: &mut [f32]) {
    for (frame, source) in out
        .chunks_mut(channels)
        .zip(stereo.as_chunks::<OUTPUT_CHANNELS>().0)
    {
        frame.fill(0.0);
        if channels == 1 {
            frame[0] = (source[0] + source[1]) * 0.5;
        } else {
            frame[..OUTPUT_CHANNELS].copy_from_slice(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread::{self, ThreadId};

    use super::*;

    /// Records the thread it was dropped on.
    struct DropThread(Arc<Mutex<Option<ThreadId>>>);

    impl Drop for DropThread {
        fn drop(&mut self) {
            *self.0.lock().unwrap() = Some(thread::current().id());
        }
    }

    #[test]
    fn a_value_owned_by_a_worker_is_dropped_by_the_owner_of_home() {
        let dropped_on = Arc::new(Mutex::new(None));
        let (owner, home) = ReturnOnDrop::new(DropThread(Arc::clone(&dropped_on)));
        thread::spawn(move || drop(owner)).join().unwrap();
        assert_eq!(*dropped_on.lock().unwrap(), None);
        drop(take_home(&home));
        assert_eq!(*dropped_on.lock().unwrap(), Some(thread::current().id()));
    }

    #[test]
    fn extra_channels_are_silent_and_mono_averages() {
        let stereo = [0.2, 0.4, 0.6, 0.8];
        let mut four = [9.0; 8];
        spread(&stereo, 4, &mut four);
        assert_eq!(four, [0.2, 0.4, 0.0, 0.0, 0.6, 0.8, 0.0, 0.0]);
        let mut mono = [9.0; 2];
        spread(&stereo, 1, &mut mono);
        assert!((mono[0] - 0.3).abs() < 1e-6 && (mono[1] - 0.7).abs() < 1e-6);
    }
}
