//! The input stream that feeds live monitoring. Its callback converts and
//! queues samples into a preallocated ring; the engine reads the ring.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use cpal::traits::{DeviceTrait, StreamTrait};
use studio_core::MAX_MONITOR_CHANNELS;
use studio_engine::monitor::{MonitorFeeder, RingMonitor, monitor_ring};
use studio_project::AudioSettings;

use super::input::{ends_stream, open_input};

/// Device buffers of input the ring holds before the callback drops input.
const RING_BUFFERS: usize = 8;
/// Samples converted at a time on the callback's stack.
const CONVERT_SAMPLES: usize = 1024;

/// A running input stream. Dropping it stops the stream.
pub(crate) struct MonitorStream {
    _stream: Box<dyn Send>,
    lost: Arc<AtomicBool>,
}

/// Opens the live input. Tests use their own.
pub(crate) type MonitorOpener =
    Arc<dyn Fn(&AudioSettings) -> Result<(MonitorStream, RingMonitor)> + Send + Sync>;

impl MonitorStream {
    /// Wraps a running stream that sets `lost` when its device goes away.
    pub(crate) fn new(stream: Box<dyn Send>, lost: Arc<AtomicBool>) -> Self {
        Self {
            _stream: stream,
            lost,
        }
    }

    /// Whether the input device went away. Open a new stream then.
    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

/// Opens the input device the settings name and returns the stream with
/// the ring end the engine reads.
pub(crate) fn open_monitor(settings: &AudioSettings) -> Result<(MonitorStream, RingMonitor)> {
    let (device, supported, config) = open_input(settings)?;
    let channels = usize::from(config.channels).clamp(1, MAX_MONITOR_CHANNELS);
    if channels != usize::from(config.channels) {
        bail!("The audio input has more channels than monitoring supports");
    }
    let frames = usize::try_from(settings.buffer_frames).unwrap_or(CONVERT_SAMPLES);
    let (feeder, ring) = monitor_ring(channels, frames * channels * RING_BUFFERS);
    let lost = Arc::new(AtomicBool::new(false));
    let on_loss = lost.clone();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => stream::<f32>(&device, config, feeder, on_loss),
        cpal::SampleFormat::F64 => stream::<f64>(&device, config, feeder, on_loss),
        cpal::SampleFormat::I16 => stream::<i16>(&device, config, feeder, on_loss),
        cpal::SampleFormat::I24 => stream::<cpal::I24>(&device, config, feeder, on_loss),
        cpal::SampleFormat::I32 => stream::<i32>(&device, config, feeder, on_loss),
        cpal::SampleFormat::U16 => stream::<u16>(&device, config, feeder, on_loss),
        format => bail!("Unsupported audio input format {format:?}"),
    }?;
    stream.play()?;
    Ok((MonitorStream::new(Box::new(stream), lost), ring))
}

fn stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut feeder: MonitorFeeder,
    lost: Arc<AtomicBool>,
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
        // May run on the audio thread, so it only raises the flag.
        move |error| {
            if ends_stream(&error) {
                lost.store(true, Ordering::Release);
            }
        },
        None,
    )?)
}
