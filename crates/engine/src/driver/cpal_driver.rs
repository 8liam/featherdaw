//! cpal output stream.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::config::{DRIVER_SCRATCH_FRAMES, MAX_BLOCK_FRAMES, OUTPUT_CHANNELS};
use crate::error::EngineError;
use crate::handle::EngineHandle;
use crate::renderer::Renderer;
use crate::types::{DeviceInfo, EngineConfig};

/// A running output stream. Dropping it stops audio.
pub struct AudioEngine {
    stream: Option<cpal::Stream>,
    /// Where the callback parks the renderer when the stream lets go of it.
    renderer: Home<Renderer>,
    sample_rate: u32,
    device_name: Option<String>,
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

impl AudioEngine {
    /// Opens the output device and starts rendering.
    pub fn start(config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError> {
        let device = find_device(config.device_name.as_deref())?;
        let name = device_name(&device);
        let supported = output_config(&device, config.preferred_sample_rate)?;
        let mut stream_config = supported.config();
        if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size()
            && (*min..=*max).contains(&config.buffer_frames)
        {
            stream_config.buffer_size = cpal::BufferSize::Fixed(config.buffer_frames);
        }
        let sample_rate = stream_config.sample_rate;
        let channels = usize::from(stream_config.channels).max(1);

        let (renderer, handle) = Renderer::new(sample_rate, MAX_BLOCK_FRAMES);
        let (mut renderer, home) = ReturnOnDrop::new(renderer);
        let mut scratch = vec![0.0_f32; DRIVER_SCRATCH_FRAMES * OUTPUT_CHANNELS];
        let device_error = handle.device_error_flag();
        let stream = device.build_output_stream::<f32, _, _>(
            stream_config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let time = info.timestamp();
                let playback = Instant::now() + time.playback.duration_since(time.callback);
                let Some(renderer) = renderer.get_mut() else {
                    out.fill(0.0);
                    return;
                };
                guarded(|| {
                    write_output(renderer, &mut scratch, channels, out, playback, sample_rate)
                });
            },
            move |error: cpal::Error| report(&error, &device_error),
            None,
        )?;
        stream.play()?;
        Ok((
            AudioEngine {
                stream: Some(stream),
                renderer: home,
                sample_rate,
                device_name: name,
            },
            handle,
        ))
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
        let host = cpal::default_host();
        let default = host.default_output_device().and_then(|d| device_name(&d));
        Ok(host
            .output_devices()?
            .filter_map(|device| device_name(&device))
            .map(|name| DeviceInfo {
                is_default: default.as_ref() == Some(&name),
                name,
            })
            .collect())
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        // Stops the stream; every backend has dropped the callback, and with
        // it parked the renderer, once this returns.
        drop(self.stream.take());
        match take_home(&self.renderer) {
            // Hosted plugins in the rack and in held garbage shut down here,
            // on the thread that owns the engine.
            Some(renderer) => drop(renderer),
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

/// Flags errors that leave the stream unusable. Called by cpal; must not allocate.
fn report(error: &cpal::Error, flag: &AtomicBool) {
    use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
        flag.store(true, Ordering::Release);
    }
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device
        .description()
        .ok()
        .map(|description| description.name().to_owned())
}

fn find_device(name: Option<&str>) -> Result<cpal::Device, EngineError> {
    let host = cpal::default_host();
    match name {
        None => host.default_output_device().ok_or(EngineError::NoDevice),
        Some(wanted) => host
            .output_devices()?
            .find(|device| device_name(device).as_deref() == Some(wanted))
            .ok_or_else(|| EngineError::DeviceNotFound(wanted.to_owned())),
    }
}

/// The device's f32 configuration, at the preferred rate when it offers it.
fn output_config(
    device: &cpal::Device,
    preferred_rate: u32,
) -> Result<cpal::SupportedStreamConfig, EngineError> {
    let default = device.default_output_config()?;
    let default_fits = default.sample_format() == cpal::SampleFormat::F32;
    if default_fits && default.sample_rate() == preferred_rate {
        return Ok(default);
    }
    let preferred = device
        .supported_output_configs()?
        .filter(|range| {
            range.sample_format() == cpal::SampleFormat::F32
                && range.channels() == default.channels()
        })
        .find_map(|range| range.try_with_sample_rate(preferred_rate));
    match preferred {
        Some(config) => Ok(config),
        None if default_fits => Ok(default),
        None => Err(EngineError::UnsupportedFormat),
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
