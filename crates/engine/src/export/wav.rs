//! Offline rendering and WAV export.

use std::ops::ControlFlow;
use std::path::Path;

use studio_core::{EngineCommand, EngineControl, PlayMode, RenderSong};

use super::finish::{Dither, apply_level, full_scale};
use super::loudness::{LoudnessMeter, measure_loudness};
use crate::config::{EXPORT_TAIL_SECONDS, MAX_BLOCK_FRAMES, OUTPUT_CHANNELS};
use crate::error::EngineError;
use crate::renderer::Renderer;
use crate::types::{BitDepth, ExportOptions, ExportReport, LevelMode, RenderedAudio, TailMode};

/// Share of the progress bar given to the song; the rest is the tail.
const SONG_SHARE: f32 = 0.95;

/// Receives the kept frames of a render, interleaved.
type Sink<'a> = &'a mut dyn FnMut(&[f32]) -> Result<(), EngineError>;
/// Reports progress from 0 to 1; `Break` stops the render.
type Progress<'a> = Option<&'a mut dyn FnMut(f32) -> ControlFlow<()>>;

/// What the render loop produced.
struct Outcome {
    /// Frames handed to the sink.
    frames: u64,
    /// Of those, frames after the end of the song or range.
    tail: u64,
    /// False when progress stopped the render.
    finished: bool,
}

/// Renders `song` offline and writes it to `path`. `setup` is sent first:
/// the `InstallProcessor` commands for the processors the song uses, created
/// for this export at `sample_rate` and `MAX_BLOCK_FRAMES`.
pub fn export_wav(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    path: &Path,
) -> Result<ExportReport, EngineError> {
    export_wav_inner(song, setup, sample_rate, options, path, None).map(|(report, _)| report)
}

/// Renders to `path` and reports progress from 0 to 1. Returning `Break` stops
/// rendering, deletes the partial file and returns `Ok(None)`.
pub fn export_wav_with_progress(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    path: &Path,
    mut progress: impl FnMut(f32) -> ControlFlow<()>,
) -> Result<Option<ExportReport>, EngineError> {
    export_wav_inner(song, setup, sample_rate, options, path, Some(&mut progress))
        .map(|(report, finished)| finished.then_some(report))
}

/// Renders `song` into memory, with the tail handled as `options.tail` says,
/// measured, and with `options.level` applied. `options.bit_depth` and
/// `options.dither` are ignored. Returning `Break` from `progress` stops
/// rendering and returns `Ok(None)`.
pub fn render_offline(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    mut progress: impl FnMut(f32) -> ControlFlow<()>,
) -> Result<Option<RenderedAudio>, EngineError> {
    render_buffer(song, setup, sample_rate, options, Some(&mut progress))
}

/// Writes `audio` to a WAV file at `bit_depth`, with TPDF dither when
/// `dither` is set and the depth is an integer one.
pub fn write_wav(
    audio: &RenderedAudio,
    bit_depth: BitDepth,
    dither: bool,
    path: &Path,
) -> Result<(), EngineError> {
    let mut writer = wav_writer(path, audio.channels, audio.sample_rate, bit_depth)?;
    let mut noise = dither.then(Dither::default);
    write_samples(&mut writer, bit_depth, &audio.samples, noise.as_mut())?;
    writer.finalize()?;
    Ok(())
}

fn render_buffer(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    progress: Progress<'_>,
) -> Result<Option<RenderedAudio>, EngineError> {
    let mut samples = Vec::new();
    let outcome = render_frames(
        song,
        setup,
        sample_rate,
        options,
        &mut |block| {
            samples.extend_from_slice(block);
            Ok(())
        },
        progress,
    )?;
    if !outcome.finished {
        return Ok(None);
    }
    if options.tail == TailMode::Wrap {
        wrap_tail(&mut samples, outcome.frames, outcome.tail);
    }
    let peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let sample_rate = sample_rate.max(1);
    let loudness = measure_loudness(&samples, OUTPUT_CHANNELS as u16, sample_rate);
    let mut audio = RenderedAudio {
        samples,
        channels: OUTPUT_CHANNELS as u16,
        sample_rate,
        peak,
        loudness,
        gain_db: 0.0,
    };
    apply_level(&mut audio, options.level);
    Ok(Some(audio))
}

/// Mixes the last `tail` of `frames` frames onto the start and drops them.
/// A tail longer than the body wraps around more than once.
fn wrap_tail(samples: &mut Vec<f32>, frames: u64, tail: u64) {
    let body = frames.saturating_sub(tail) as usize;
    if body == 0 {
        return;
    }
    for frame in body..frames as usize {
        let target = (frame - body) % body;
        for channel in 0..OUTPUT_CHANNELS {
            samples[target * OUTPUT_CHANNELS + channel] +=
                samples[frame * OUTPUT_CHANNELS + channel];
        }
    }
    samples.truncate(body * OUTPUT_CHANNELS);
}

/// Bits and sample format of an export format.
fn format_of(depth: BitDepth) -> (u16, hound::SampleFormat) {
    match depth {
        BitDepth::Sixteen => (16, hound::SampleFormat::Int),
        BitDepth::TwentyFour => (24, hound::SampleFormat::Int),
        BitDepth::Float32 => (32, hound::SampleFormat::Float),
    }
}

fn wav_writer(
    path: &Path,
    channels: u16,
    sample_rate: u32,
    depth: BitDepth,
) -> Result<hound::WavWriter<std::io::BufWriter<std::fs::File>>, EngineError> {
    let (bits_per_sample, sample_format) = format_of(depth);
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample,
        sample_format,
    };
    Ok(hound::WavWriter::create(path, spec)?)
}

/// Writes `samples`, rounded to `depth`. `dither` adds TPDF noise before
/// rounding; float depth is written as is.
fn write_samples<W: std::io::Write + std::io::Seek>(
    writer: &mut hound::WavWriter<W>,
    depth: BitDepth,
    samples: &[f32],
    mut dither: Option<&mut Dither>,
) -> Result<(), EngineError> {
    let Some(scale) = full_scale(depth) else {
        for &sample in samples {
            writer.write_sample(sample)?;
        }
        return Ok(());
    };
    for &sample in samples {
        let noise = dither.as_mut().map_or(0.0, |dither| dither.noise(scale));
        let value = (sample + noise).clamp(-1.0, 1.0) * scale;
        writer.write_sample(value.round() as i32)?;
    }
    Ok(())
}

fn export_wav_inner(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    path: &Path,
    progress: Progress<'_>,
) -> Result<(ExportReport, bool), EngineError> {
    if options.tail == TailMode::Wrap || options.level != LevelMode::Off {
        // The start changes after the tail is rendered, and the level needs
        // the whole render measured, so the file is held in memory first.
        let Some(audio) = render_buffer(song, setup, sample_rate, options, progress)? else {
            return Ok((ExportReport::default(), false));
        };
        write_wav(&audio, options.bit_depth, options.dither, path)?;
        return Ok((ExportReport::from(&audio), true));
    }
    let mut writer = wav_writer(
        path,
        OUTPUT_CHANNELS as u16,
        sample_rate.max(1),
        options.bit_depth,
    )?;
    let mut peak = 0.0_f32;
    let mut meter = LoudnessMeter::new(OUTPUT_CHANNELS as u16, sample_rate.max(1));
    let mut dither = options.dither.then(Dither::default);
    let outcome = render_frames(
        song,
        setup,
        sample_rate,
        options,
        &mut |block| {
            peak = block
                .iter()
                .fold(peak, |peak, sample| peak.max(sample.abs()));
            meter.push(block);
            write_samples(&mut writer, options.bit_depth, block, dither.as_mut())
        },
        progress,
    )?;
    let report = ExportReport {
        frames: outcome.frames,
        peak,
        loudness: meter.reading(),
        gain_db: 0.0,
    };
    if !outcome.finished {
        drop(writer);
        std::fs::remove_file(path).map_err(hound::Error::IoError)?;
        return Ok((report, false));
    }
    writer.finalize()?;
    Ok((report, true))
}

/// The render loop: plays `song` from the start of the range and hands every
/// kept frame to `sink`.
fn render_frames(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    sink: Sink<'_>,
    mut progress: Progress<'_>,
) -> Result<Outcome, EngineError> {
    let stopped = Outcome {
        frames: 0,
        tail: 0,
        finished: false,
    };
    if progress
        .as_mut()
        .is_some_and(|report| report(0.0).is_break())
    {
        return Ok(stopped);
    }
    let sample_rate = sample_rate.max(1);
    let mut song = song.clone();
    // A file holds the arrangement, never the launch grid.
    song.performance = Default::default();
    // A render plays its range once; the time selection only loops playback.
    song.loop_region = None;
    song.markers.clear();
    let start_tick = match options.range {
        Some(range) => {
            song.song_length = range.end.max(range.start);
            range.start.min(song.song_length)
        }
        None => studio_core::Tick::ZERO,
    };
    let span = song.song_length.0.saturating_sub(start_tick.0).max(1);
    let (mut renderer, mut handle) = Renderer::new(sample_rate, MAX_BLOCK_FRAMES);
    let mut start = vec![
        EngineCommand::SwapSong(Box::new(song)),
        EngineCommand::SetPlayMode(PlayMode::Song),
    ];
    if start_tick > studio_core::Tick::ZERO {
        start.push(EngineCommand::SetPosition(start_tick));
    }
    start.push(EngineCommand::Play);
    for command in setup.into_iter().chain(start) {
        handle.send(command).map_err(|_| EngineError::QueueFull)?;
    }
    renderer.settle_offline();

    let tail = match options.tail {
        TailMode::Cut => 0,
        TailMode::Leave | TailMode::Wrap => u64::from(sample_rate) * u64::from(EXPORT_TAIL_SECONDS),
    };
    let mut block = vec![0.0_f32; MAX_BLOCK_FRAMES * OUTPUT_CHANNELS];
    // Frames written, and frames rendered. The first `latency` rendered
    // frames are the plugin delay before the song starts, so they are
    // dropped and the same amount is rendered past the end.
    let mut frames = 0;
    let mut rendered = 0;
    let mut latency: Option<u64> = None;
    let mut end: Option<u64> = None;
    while end.is_none_or(|end| rendered < end) {
        let now = end.map_or(MAX_BLOCK_FRAMES, |end| {
            (end - rendered).min(MAX_BLOCK_FRAMES as u64) as usize
        });
        let song_end = renderer.render_export_block(&mut block[..now * OUTPUT_CHANNELS]);
        let latency = *latency.get_or_insert(renderer.output_latency() as u64);
        if let Some(offset) = song_end {
            end = Some(rendered + offset as u64 + tail + latency);
        }
        let kept = end.map_or(now, |end| (end - rendered).min(now as u64) as usize);
        let skipped = latency.saturating_sub(rendered).min(kept as u64) as usize;
        sink(&block[skipped * OUTPUT_CHANNELS..kept * OUTPUT_CHANNELS])?;
        handle.collect_garbage();
        rendered += kept as u64;
        frames += (kept - skipped) as u64;
        if let Some(progress) = &mut progress {
            // Use musical position while tempo automation can change the frame count.
            // Reserve the final part of the bar for the render tail.
            let fraction = if let Some(end) = end {
                let remaining = end.saturating_sub(rendered);
                let tail = tail + latency;
                1.0 - (1.0 - SONG_SHARE) * (remaining as f32 / tail.max(1) as f32)
            } else {
                let tick = handle
                    .latest_state()
                    .playhead
                    .0
                    .saturating_sub(start_tick.0);
                SONG_SHARE * (tick as f32 / span as f32).min(1.0)
            };
            if progress(fraction).is_break() {
                return Ok(Outcome { frames, ..stopped });
            }
        }
    }
    Ok(Outcome {
        frames,
        tail: tail.min(frames),
        finished: true,
    })
}
