//! Audio capture. The device callback only timestamps and queues samples.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use studio_engine::monitor::{PrintFeeder, PrintReader, print_ring};
use studio_engine::{StreamEvent, stream_event};
use studio_project::AudioSettings;

const PACKET_FRAMES: usize = 256;
const QUEUE_PACKETS: usize = 512;
const PREROLL: Duration = Duration::from_secs(1);
/// Seconds of printed audio the ring between the engine and the writer
/// holds.
const PRINT_RING_SECONDS: usize = 4;
/// How long the writer sleeps when the ring is empty.
const WRITER_IDLE: Duration = Duration::from_millis(3);

pub(crate) struct AudioTake {
    pub(crate) path: PathBuf,
    pub(crate) sample_rate: u32,
    pub(crate) frames: usize,
}

pub(crate) struct InputCapture {
    stream: Option<cpal::Stream>,
    origin: Arc<OnceLock<Instant>>,
    writer: Option<JoinHandle<Result<Option<AudioTake>>>>,
    /// The input device went away during the take.
    lost: Arc<AtomicBool>,
    /// Tells a print writer the engine has stopped feeding it.
    stop: Option<Arc<AtomicBool>>,
    /// The user's round-trip correction, in microseconds.
    offset_us: i32,
}

struct Packet {
    time: Instant,
    samples: [f32; PACKET_FRAMES * 2],
    len: usize,
}

pub(crate) fn input_devices() -> Result<Vec<String>> {
    Ok(cpal::default_host()
        .input_devices()?
        .filter_map(|device| name(&device))
        .collect())
}

fn name(device: &cpal::Device) -> Option<String> {
    Some(device.description().ok()?.name().to_owned())
}

/// The input device the settings name, or the default one, and the
/// stream config closest to the settings.
pub(crate) fn open_input(
    settings: &AudioSettings,
) -> Result<(
    cpal::Device,
    cpal::SupportedStreamConfig,
    cpal::StreamConfig,
)> {
    let host = cpal::default_host();
    let device = match settings.input_device_name.as_deref() {
        Some(wanted) => host
            .input_devices()?
            .find(|device| name(device).as_deref() == Some(wanted)),
        None => host.default_input_device(),
    }
    .context("Audio input device is unavailable")?;
    let default = device.default_input_config()?;
    let supported = if default.sample_rate() == settings.sample_rate {
        default
    } else {
        device
            .supported_input_configs()?
            .filter(|config| {
                config.channels() == default.channels()
                    && config.sample_format() == default.sample_format()
            })
            .find_map(|config| config.try_with_sample_rate(settings.sample_rate))
            .unwrap_or(default)
    };
    let mut config = supported.config();
    if let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size()
        && (*min..=*max).contains(&settings.buffer_frames)
    {
        config.buffer_size = cpal::BufferSize::Fixed(settings.buffer_frames);
    }
    Ok((device, supported, config))
}

impl InputCapture {
    /// Starts capturing stereo input `pair` (0 is inputs 1 and 2) into a
    /// WAV beside the project. A missing pair falls back to the first.
    pub(crate) fn start(
        settings: &AudioSettings,
        project: Option<&Path>,
        pair: u8,
    ) -> Result<Self> {
        let (device, supported, config) = open_input(settings)?;
        let pair_start = u16::from(pair).saturating_mul(2);
        let pair_start = if pair_start < config.channels {
            pair_start
        } else {
            0
        };
        let first = usize::from(pair_start);
        let (producer, consumer) = rtrb::RingBuffer::new(QUEUE_PACKETS);
        let failed = Arc::new(AtomicBool::new(false));
        let lost = Arc::new(AtomicBool::new(false));
        let attempted = match supported.sample_format() {
            cpal::SampleFormat::F32 => stream::<f32>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            cpal::SampleFormat::F64 => stream::<f64>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            cpal::SampleFormat::I16 => stream::<i16>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            cpal::SampleFormat::I24 => stream::<cpal::I24>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            cpal::SampleFormat::I32 => stream::<i32>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            cpal::SampleFormat::U16 => stream::<u16>(
                &device,
                config,
                first,
                producer,
                failed.clone(),
                lost.clone(),
            ),
            format => bail!("Unsupported audio input format {format:?}"),
        }?;
        let path = take_path(project)?;
        let spec = hound::WavSpec {
            channels: (config.channels - pair_start).min(2),
            sample_rate: config.sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        attempted.play()?;
        let origin = Arc::new(OnceLock::new());
        let start = origin.clone();
        let writer = thread::Builder::new()
            .name("FeatherDAW WAV capture".into())
            .spawn(move || write_take(path, spec, consumer, &start, &failed))?;
        Ok(Self {
            stream: Some(attempted),
            origin,
            writer: Some(writer),
            lost,
            stop: None,
            offset_us: settings.record_offset_us,
        })
    }

    /// Starts writing a printed take: a track after its effects, at
    /// `sample_rate`, as the engine feeds it through the returned sink.
    /// The engine aligns the first frame with the take's start.
    pub(crate) fn print(sample_rate: u32, project: Option<&Path>) -> Result<(Self, PrintFeeder)> {
        let path = take_path(project)?;
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let capacity = sample_rate as usize * 2 * PRINT_RING_SECONDS;
        let (feeder, reader) = print_ring(capacity);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let writer = thread::Builder::new()
            .name("FeatherDAW print capture".into())
            .spawn(move || write_print(path, spec, reader, &stopped))?;
        Ok((
            Self {
                stream: None,
                origin: Arc::new(OnceLock::new()),
                writer: Some(writer),
                lost: Arc::default(),
                stop: Some(stop),
                // The engine prints in step with the transport: no round trip.
                offset_us: 0,
            },
            feeder,
        ))
    }

    /// Sets when the take's first frame was heard, the playback time of the
    /// first recorded transport frame.
    pub(crate) fn mark_start(&self, time: Instant) {
        let _ = self.origin.set(aligned_origin(time, self.offset_us));
    }

    /// Whether the input device went away. The take ends there.
    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    pub(crate) fn finish(mut self) -> Result<Option<AudioTake>> {
        self.stream.take();
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Release);
        }
        self.writer.take().map_or(Ok(None), |writer| {
            writer
                .join()
                .map_err(|_| anyhow::anyhow!("Audio recording writer stopped"))?
        })
    }
}

impl Drop for InputCapture {
    fn drop(&mut self) {
        self.stream.take();
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Release);
        }
    }
}

/// The capture time that lines up with transport frame zero. Device
/// timestamps already carry the latency the input and output devices
/// report (cpal adds the CoreAudio device latency and safety offset), so
/// sound played at `start` and looped back is stamped `start`. `offset_us`
/// corrects what the devices leave out: positive when takes land late.
pub(crate) fn aligned_origin(start: Instant, offset_us: i32) -> Instant {
    let offset = Duration::from_micros(u64::from(offset_us.unsigned_abs()));
    if offset_us >= 0 {
        start + offset
    } else {
        start.checked_sub(offset).unwrap_or(start)
    }
}

/// A new take file in a recordings folder beside the project, or in the
/// config folder for an unsaved project.
fn take_path(project: Option<&Path>) -> Result<PathBuf> {
    let dir = match project
        .and_then(Path::parent)
        .filter(|path| !path.as_os_str().is_empty())
    {
        Some(path) => path.to_path_buf(),
        None => studio_utils::paths::config_dir()?,
    }
    .join("recordings");
    fs::create_dir_all(&dir)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    Ok(dir.join(format!("Take {stamp}.wav")))
}

/// Writes what the engine prints until `stop` is set and the ring is
/// empty. A take with no samples leaves no file.
fn write_print(
    path: PathBuf,
    spec: hound::WavSpec,
    mut reader: PrintReader,
    stop: &AtomicBool,
) -> Result<Option<AudioTake>> {
    let mut writer: Option<hound::WavWriter<BufWriter<File>>> = None;
    let mut samples = Vec::new();
    let mut written = 0_usize;
    let result = (|| {
        loop {
            let stopping = stop.load(Ordering::Acquire);
            samples.clear();
            if reader.drain_into(&mut samples) == 0 {
                if stopping {
                    break;
                }
                thread::park_timeout(WRITER_IDLE);
                continue;
            }
            if writer.is_none() {
                let file = File::options().write(true).create_new(true).open(&path)?;
                writer = Some(hound::WavWriter::new(BufWriter::new(file), spec)?);
            }
            if let Some(wav) = writer.as_mut() {
                for &sample in &samples {
                    wav.write_sample(sample)?;
                }
            }
            written += samples.len();
        }
        let Some(wav) = writer.take() else {
            return Ok(None);
        };
        wav.finalize()?;
        Ok(Some(AudioTake {
            path: path.clone(),
            sample_rate: spec.sample_rate,
            frames: written / usize::from(spec.channels),
        }))
    })();
    if result.is_err() {
        drop(writer);
        let _ = fs::remove_file(&path);
    }
    result
}

/// Whether a cpal error means the stream delivers nothing more.
pub(super) fn ends_stream(error: &cpal::Error) -> bool {
    matches!(
        stream_event(error),
        Some(StreamEvent::DeviceLost | StreamEvent::FormatChanged)
    )
}

fn stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    skipped: usize,
    mut producer: rtrb::Producer<Packet>,
    failed: Arc<AtomicBool>,
    lost: Arc<AtomicBool>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let channels = usize::from(config.channels);
    let saved = (channels - skipped).min(2);
    let rate = f64::from(config.sample_rate);
    Ok(device.build_input_stream(
        config,
        move |samples: &[T], info: &cpal::InputCallbackInfo| {
            let times = info.timestamp();
            let now = Instant::now();
            let first = now
                .checked_sub(times.callback.duration_since(times.capture))
                .unwrap_or(now);
            for (index, chunk) in samples.chunks(PACKET_FRAMES * channels).enumerate() {
                let mut packet = Packet {
                    time: first + Duration::from_secs_f64((index * PACKET_FRAMES) as f64 / rate),
                    samples: [0.0; PACKET_FRAMES * 2],
                    len: chunk.len() / channels * saved,
                };
                for (source, dest) in chunk
                    .chunks_exact(channels)
                    .zip(packet.samples.chunks_mut(saved))
                {
                    for (&sample, output) in source[skipped..].iter().zip(dest) {
                        *output = sample.to_sample::<f32>();
                    }
                }
                if producer.push(packet).is_err() {
                    failed.store(true, Ordering::Release);
                    break;
                }
            }
        },
        // An underrun or a reroute does not end the take.
        move |error| {
            if ends_stream(&error) {
                lost.store(true, Ordering::Release);
            }
        },
        None,
    )?)
}

fn write_take(
    path: PathBuf,
    spec: hound::WavSpec,
    mut consumer: rtrb::Consumer<Packet>,
    origin: &OnceLock<Instant>,
    failed: &AtomicBool,
) -> Result<Option<AudioTake>> {
    let mut pending = VecDeque::<Packet>::new();
    let mut writer = None;
    let mut frames = 0;
    let result = (|| {
        loop {
            while let Ok(packet) = consumer.pop() {
                pending.push_back(packet);
                if let Some(start) = origin.get() {
                    for packet in pending.drain(..) {
                        write_packet(&path, spec, &mut writer, &mut frames, *start, packet)?;
                    }
                } else if let Some(last) = pending.back() {
                    let cutoff = last.time.checked_sub(PREROLL);
                    while pending
                        .front()
                        .is_some_and(|first| Some(first.time) < cutoff)
                    {
                        pending.pop_front();
                    }
                }
            }
            if consumer.is_abandoned() {
                if consumer.is_empty() {
                    if let Some(start) = origin.get() {
                        for packet in pending.drain(..) {
                            write_packet(&path, spec, &mut writer, &mut frames, *start, packet)?;
                        }
                    }
                    break;
                }
                continue;
            }
            thread::park_timeout(Duration::from_millis(3));
        }
        if failed.load(Ordering::Acquire) {
            bail!("The audio input lost samples");
        }
        if let Some(writer) = writer.take() {
            writer.finalize()?;
            return Ok(Some(AudioTake {
                path: path.clone(),
                sample_rate: spec.sample_rate,
                frames,
            }));
        }
        Ok(None)
    })();
    if result.is_err() {
        drop(writer);
        let _ = fs::remove_file(&path);
    }
    result
}

fn write_packet(
    path: &Path,
    spec: hound::WavSpec,
    writer: &mut Option<hound::WavWriter<BufWriter<File>>>,
    frames: &mut usize,
    origin: Instant,
    packet: Packet,
) -> Result<()> {
    let channels = usize::from(spec.channels);
    let rate = f64::from(spec.sample_rate);
    let trim = if let Some(early) = origin.checked_duration_since(packet.time) {
        (early.as_secs_f64() * rate).round() as usize * channels
    } else {
        0
    };
    // Use one time alignment for the entire take. Callback arrival jitter
    // cannot insert or remove samples between subsequent packets.
    if writer.is_none() && trim >= packet.len {
        return Ok(());
    }
    if writer.is_none() {
        let file = File::options().write(true).create_new(true).open(path)?;
        let mut wav = hound::WavWriter::new(BufWriter::new(file), spec)?;
        let gap = (packet
            .time
            .saturating_duration_since(origin)
            .min(PREROLL)
            .as_secs_f64()
            * rate)
            .round() as usize;
        for _ in 0..gap * channels {
            wav.write_sample(0.0_f32)?;
        }
        *frames += gap;
        *writer = Some(wav);
    }
    if let Some(wav) = writer {
        let samples = &packet.samples[if *frames == 0 { trim } else { 0 }..packet.len];
        for &sample in samples {
            wav.write_sample(sample)?;
        }
        *frames += samples.len() / channels;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn test_take(dir: &Path) -> AudioTake {
    let path = dir.join("take.wav");
    let (mut producer, consumer) = rtrb::RingBuffer::new(4);
    let time = Instant::now();
    let mut packet = Packet {
        time,
        samples: [0.0; PACKET_FRAMES * 2],
        len: 4,
    };
    packet.samples[..4].copy_from_slice(&[0.1, 0.2, 0.3, 0.4]);
    assert!(producer.push(packet).is_ok());
    drop(producer);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 1_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let origin = OnceLock::from(time + Duration::from_millis(2));
    let take = write_take(path, spec, consumer, &origin, &AtomicBool::new(false))
        .unwrap()
        .unwrap();
    assert_eq!(take.frames, 2);
    let mut wav = hound::WavReader::open(&take.path).unwrap();
    assert_eq!(
        wav.samples::<f32>().collect::<Result<Vec<_>, _>>().unwrap(),
        [0.3, 0.4]
    );
    take
}

#[cfg(test)]
pub(crate) fn test_print(dir: &Path) -> AudioTake {
    use studio_core::PrintSink as _;
    let project = dir.join("song.osp");
    let (capture, mut feeder) = InputCapture::print(1_000, Some(&project)).unwrap();
    assert_eq!(feeder.push(&[0.1, 0.2, 0.3, 0.4]), 4);
    let take = capture.finish().unwrap().unwrap();
    assert_eq!(take.frames, 2);
    assert!(take.path.starts_with(dir.join("recordings")));
    let mut wav = hound::WavReader::open(&take.path).unwrap();
    assert_eq!(wav.spec().channels, 2);
    assert_eq!(
        wav.samples::<f32>().collect::<Result<Vec<_>, _>>().unwrap(),
        [0.1, 0.2, 0.3, 0.4]
    );
    take
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    /// One beat at 120 BPM.
    const GRID_FRAME: usize = 24_000;
    const TAKE_FRAMES: usize = 32_768;

    fn seconds(value: f64) -> Duration {
        Duration::from_secs_f64(value)
    }

    /// A click played on transport frame `GRID_FRAME`, sent from the
    /// output straight back into the input, as a loopback cable does. The
    /// devices report part of their latency (cpal folds that into the
    /// timestamps) and leave `hidden` seconds unreported. The input clock
    /// runs `phase` frames off the output clock. Returns the frame the
    /// click lands on in the written take.
    fn loopback(dir: &Path, hidden: f64, phase: f64, offset_us: i32) -> usize {
        let base = Instant::now();
        let output_reported = 0.005;
        let rate = f64::from(RATE);
        // The output callback runs at `base`; cpal stamps its playback
        // `output_reported` later, and the engine starts the take there.
        let started_at = base + seconds(output_reported);
        // The converters really take `hidden` longer than reported.
        let heard = output_reported + hidden / 2.0 + GRID_FRAME as f64 / rate;
        // Input frame n is sampled at `input_start + n / rate`.
        let input_start = 0.002 + phase / rate;
        let click = ((heard - input_start) * rate).round() as usize;
        // cpal stamps a capture as its callback time less the reported
        // input latency (4 ms here), which cancels that part exactly; the
        // hidden input half shows up as a late stamp.
        let stamp_error = hidden / 2.0;
        let (mut producer, consumer) = rtrb::RingBuffer::new(QUEUE_PACKETS);
        for start in (0..TAKE_FRAMES).step_by(PACKET_FRAMES) {
            let mut packet = Packet {
                time: base + seconds(input_start + stamp_error + start as f64 / rate),
                samples: [0.0; PACKET_FRAMES * 2],
                len: PACKET_FRAMES,
            };
            if (start..start + PACKET_FRAMES).contains(&click) {
                packet.samples[click - start] = 1.0;
            }
            assert!(producer.push(packet).is_ok());
        }
        drop(producer);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: RATE,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let path = dir.join(format!("loopback {hidden} {phase} {offset_us}.wav"));
        let origin = OnceLock::from(aligned_origin(started_at, offset_us));
        let take = write_take(path, spec, consumer, &origin, &AtomicBool::new(false))
            .unwrap()
            .unwrap();
        let mut wav = hound::WavReader::open(&take.path).unwrap();
        let samples: Vec<f32> = wav.samples::<f32>().collect::<Result<_, _>>().unwrap();
        samples.iter().position(|&sample| sample == 1.0).unwrap()
    }

    #[test]
    fn a_looped_back_click_lands_on_the_grid_within_one_sample() {
        let dir = tempfile::tempdir().unwrap();
        // 1.3 ms the devices do not report, corrected by the user offset.
        let hidden = 0.0013;
        for phase in [0.0, 0.25, 0.5, 0.83] {
            let frame = loopback(dir.path(), hidden, phase, 1_300);
            assert!(
                frame.abs_diff(GRID_FRAME) <= 1,
                "phase {phase}: landed on {frame}"
            );
        }
        // Reported latency alone is compensated without any offset.
        let frame = loopback(dir.path(), 0.0, 0.4, 0);
        assert!(frame.abs_diff(GRID_FRAME) <= 1, "landed on {frame}");
        // Without the offset, the unreported part makes the take late.
        let late = loopback(dir.path(), hidden, 0.0, 0);
        assert_eq!(
            late - GRID_FRAME,
            (hidden * f64::from(RATE)).round() as usize
        );
    }

    #[test]
    fn an_underrun_does_not_end_a_take_but_a_lost_device_does() {
        use cpal::ErrorKind;
        for kind in [
            ErrorKind::Xrun,
            ErrorKind::DeviceChanged,
            ErrorKind::RealtimeDenied,
        ] {
            assert!(!ends_stream(&kind.into()), "{kind:?}");
        }
        for kind in [ErrorKind::DeviceNotAvailable, ErrorKind::StreamInvalidated] {
            assert!(ends_stream(&kind.into()), "{kind:?}");
        }
    }

    #[test]
    fn a_negative_offset_moves_the_origin_earlier() {
        let start = Instant::now() + Duration::from_secs(1);
        assert_eq!(
            aligned_origin(start, -2_000),
            start - Duration::from_millis(2)
        );
        assert_eq!(aligned_origin(start, 0), start);
    }
}
