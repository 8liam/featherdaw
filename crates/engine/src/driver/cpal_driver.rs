//! cpal output stream.

use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::types::{
    Connect, OutputBackend, OutputStream, StreamCallbacks, StreamEvent, StreamFormat,
};
use crate::error::EngineError;
use crate::types::{DeviceInfo, EngineConfig};

/// The system's audio devices.
#[derive(Debug, Clone, Copy, Default)]
pub struct CpalBackend;

impl OutputBackend for CpalBackend {
    fn open(
        &self,
        config: &EngineConfig,
        connect: Connect<'_>,
    ) -> Result<OutputStream, EngineError> {
        let device = find_device(config.device_name.as_deref())?;
        let supported = output_config(&device, config)?;
        let mut stream_config = supported.config();
        if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size()
            && (*min..=*max).contains(&config.buffer_frames)
        {
            stream_config.buffer_size = cpal::BufferSize::Fixed(config.buffer_frames);
        }
        let StreamCallbacks {
            mut render,
            mut event,
        } = connect(&StreamFormat {
            sample_rate: stream_config.sample_rate,
            channels: usize::from(stream_config.channels),
            device_name: device_name(&device),
        });
        let stream = device.build_output_stream::<f32, _, _>(
            stream_config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let time = info.timestamp();
                let playback = Instant::now() + time.playback.duration_since(time.callback);
                render(out, playback);
            },
            move |error: cpal::Error| {
                if let Some(reported) = stream_event(&error) {
                    event(reported);
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(Box::new(stream))
    }

    fn devices(&self) -> Result<Vec<DeviceInfo>, EngineError> {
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

/// What a cpal stream error means for the stream, input or output. `None`
/// when it keeps running as before. Must not allocate.
pub fn stream_event(error: &cpal::Error) -> Option<StreamEvent> {
    use cpal::ErrorKind;
    match error.kind() {
        ErrorKind::RealtimeDenied => None,
        ErrorKind::Xrun => Some(StreamEvent::Xrun),
        ErrorKind::DeviceChanged => Some(StreamEvent::Rerouted),
        ErrorKind::StreamInvalidated => Some(StreamEvent::FormatChanged),
        _ => Some(StreamEvent::DeviceLost),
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

/// The device's f32 configuration, at the preferred rate when it offers it
/// and `config` does not leave the rate to the device.
fn output_config(
    device: &cpal::Device,
    config: &EngineConfig,
) -> Result<cpal::SupportedStreamConfig, EngineError> {
    let default = device.default_output_config()?;
    let default_fits = default.sample_format() == cpal::SampleFormat::F32;
    let preferred_rate = config.preferred_sample_rate;
    if default_fits && (config.follow_device_rate || default.sample_rate() == preferred_rate) {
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
    use cpal::ErrorKind;

    use super::*;

    #[test]
    fn only_errors_that_end_the_stream_become_faults() {
        let event = |kind: ErrorKind| stream_event(&kind.into());
        assert_eq!(event(ErrorKind::RealtimeDenied), None);
        assert_eq!(event(ErrorKind::Xrun), Some(StreamEvent::Xrun));
        assert_eq!(event(ErrorKind::DeviceChanged), Some(StreamEvent::Rerouted));
        assert_eq!(
            event(ErrorKind::StreamInvalidated),
            Some(StreamEvent::FormatChanged)
        );
        for kind in [ErrorKind::DeviceNotAvailable, ErrorKind::BackendError] {
            assert_eq!(event(kind), Some(StreamEvent::DeviceLost));
        }
    }
}
