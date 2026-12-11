//! The input stream that feeds live monitoring. Its callback converts and
//! queues samples into a preallocated ring; the engine reads the ring.

use anyhow::{Result, bail};
use cpal::traits::{DeviceTrait, StreamTrait};
use studio_core::MAX_MONITOR_CHANNELS;
use studio_engine::monitor::{MonitorFeeder, RingMonitor, monitor_ring};
use studio_project::AudioSettings;

use super::input::open_input;

/// Device buffers of input the ring holds before the callback drops input.
const RING_BUFFERS: usize = 8;
/// Samples converted at a time on the callback's stack.
const CONVERT_SAMPLES: usize = 1024;

/// A running input stream. Dropping it stops the stream.
pub(crate) struct MonitorStream {
    _stream: cpal::Stream,
}

impl MonitorStream {
    /// Opens the input device the settings name and returns the stream with
    /// the ring end the engine reads.
    pub(crate) fn start(settings: &AudioSettings) -> Result<(Self, RingMonitor)> {
        let (device, supported, config) = open_input(settings)?;
        let channels = usize::from(config.channels).clamp(1, MAX_MONITOR_CHANNELS);
        if channels != usize::from(config.channels) {
            bail!("The audio input has more channels than monitoring supports");
        }
        let frames = usize::try_from(settings.buffer_frames).unwrap_or(CONVERT_SAMPLES);
        let (feeder, ring) = monitor_ring(channels, frames * channels * RING_BUFFERS);
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => stream::<f32>(&device, config, feeder),
            cpal::SampleFormat::F64 => stream::<f64>(&device, config, feeder),
            cpal::SampleFormat::I16 => stream::<i16>(&device, config, feeder),
            cpal::SampleFormat::I24 => stream::<cpal::I24>(&device, config, feeder),
            cpal::SampleFormat::I32 => stream::<i32>(&device, config, feeder),
            cpal::SampleFormat::U16 => stream::<u16>(&device, config, feeder),
            format => bail!("Unsupported audio input format {format:?}"),
        }?;
        stream.play()?;
        Ok((Self { _stream: stream }, ring))
    }
}

fn stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut feeder: MonitorFeeder,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    Ok(device.build_input_stream(
        config,
        move |samples: &[T], _: &cpal::InputCallbackInfo| {
            let mut converted = [0.0_f32; CONVERT_SAMPLES];
            for chunk in samples.chunks(CONVERT_SAMPLES) {
                for (output, &sample) in converted.iter_mut().zip(chunk) {
                    *output = sample.to_sample::<f32>();
                }
                // A full ring drops the rest; the engine trims what it holds.
                feeder.push(&converted[..chunk.len()]);
            }
        },
        |error| tracing::warn!(%error, "monitor input stream failed"),
        None,
    )?)
}
