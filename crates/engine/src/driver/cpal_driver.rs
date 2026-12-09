//! cpal output stream.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::config::{DRIVER_SCRATCH_FRAMES, MAX_BLOCK_FRAMES, OUTPUT_CHANNELS};
use crate::error::EngineError;
use crate::handle::EngineHandle;
use crate::renderer::Renderer;
use crate::types::{DeviceInfo, EngineConfig};

/// A running output stream. Dropping it stops audio.
pub struct AudioEngine {
    _stream: cpal::Stream,
    sample_rate: u32,
}

impl AudioEngine {
    /// Opens the output device and starts rendering.
    pub fn start(config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError> {
        let device = find_device(config.device_name.as_deref())?;
        let supported = output_config(&device, config.preferred_sample_rate)?;
        let mut stream_config = supported.config();
        if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size()
            && (*min..=*max).contains(&config.buffer_frames)
        {
            stream_config.buffer_size = cpal::BufferSize::Fixed(config.buffer_frames);
        }
        let sample_rate = stream_config.sample_rate;
        let channels = usize::from(stream_config.channels).max(1);

        let (mut renderer, handle) = Renderer::new(sample_rate, MAX_BLOCK_FRAMES);
        let mut scratch = vec![0.0_f32; DRIVER_SCRATCH_FRAMES * OUTPUT_CHANNELS];
        let device_error = handle.device_error_flag();
        let stream = device.build_output_stream::<f32, _, _>(
            stream_config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let time = info.timestamp();
                let playback = Instant::now() + time.playback.duration_since(time.callback);
                guarded(|| {
                    write_output(
                        &mut renderer,
                        &mut scratch,
                        channels,
                        out,
                        playback,
                        sample_rate,
                    )
                });
            },
            move |error: cpal::Error| report(&error, &device_error),
            None,
        )?;
        stream.play()?;
        Ok((
            AudioEngine {
                _stream: stream,
                sample_rate,
            },
            handle,
        ))
    }

    /// Rate the stream runs at.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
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
    use super::*;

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
