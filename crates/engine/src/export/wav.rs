//! WAV export.

use std::ops::ControlFlow;
use std::path::Path;

use studio_core::{EngineCommand, EngineControl, PlayMode, RenderSong};

use crate::config::{EXPORT_TAIL_SECONDS, FULL_SCALE_24_BIT, MAX_BLOCK_FRAMES, OUTPUT_CHANNELS};
use crate::error::EngineError;
use crate::renderer::Renderer;
use crate::types::{BitDepth, ExportOptions, ExportReport};

/// Bits and full-scale value of an export format.
fn format_of(depth: BitDepth) -> (u16, f32) {
    match depth {
        BitDepth::Sixteen => (16, f32::from(i16::MAX)),
        BitDepth::TwentyFour => (24, FULL_SCALE_24_BIT),
    }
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

fn export_wav_inner(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    sample_rate: u32,
    options: &ExportOptions,
    path: &Path,
    mut progress: Option<&mut dyn FnMut(f32) -> ControlFlow<()>>,
) -> Result<(ExportReport, bool), EngineError> {
    if progress
        .as_mut()
        .is_some_and(|report| report(0.0).is_break())
    {
        return Ok((
            ExportReport {
                frames: 0,
                peak: 0.0,
            },
            false,
        ));
    }
    let sample_rate = sample_rate.max(1);
    let (mut renderer, mut handle) = Renderer::new(sample_rate, MAX_BLOCK_FRAMES);
    let start = [
        EngineCommand::SwapSong(Box::new(song.clone())),
        EngineCommand::SetPlayMode(PlayMode::Song),
        EngineCommand::Play,
    ];
    for command in setup.into_iter().chain(start) {
        handle.send(command).map_err(|_| EngineError::QueueFull)?;
    }
    renderer.settle_offline();

    let tail = u64::from(sample_rate) * u64::from(EXPORT_TAIL_SECONDS);
    let (bits_per_sample, full_scale) = format_of(options.bit_depth);
    let spec = hound::WavSpec {
        channels: OUTPUT_CHANNELS as u16,
        sample_rate,
        bits_per_sample,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let mut block = vec![0.0_f32; MAX_BLOCK_FRAMES * OUTPUT_CHANNELS];
    let mut peak = 0.0_f32;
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
        for &sample in &block[skipped * OUTPUT_CHANNELS..kept * OUTPUT_CHANNELS] {
            peak = peak.max(sample.abs());
            writer.write_sample((sample.clamp(-1.0, 1.0) * full_scale).round() as i32)?;
        }
        handle.collect_garbage();
        rendered += kept as u64;
        frames += (kept - skipped) as u64;
        if let Some(progress) = &mut progress {
            // Use musical position while tempo automation can change the frame count.
            // Reserve the final part of the bar for the fixed render tail.
            const SONG_SHARE: f32 = 0.95;
            let fraction = if let Some(end) = end {
                let remaining = end.saturating_sub(rendered);
                let tail = tail + latency;
                1.0 - (1.0 - SONG_SHARE) * (remaining as f32 / tail.max(1) as f32)
            } else {
                let tick = handle.latest_state().playhead.0;
                SONG_SHARE * (tick as f32 / song.song_length.0.max(1) as f32).min(1.0)
            };
            if progress(fraction).is_break() {
                drop(writer);
                std::fs::remove_file(path).map_err(hound::Error::IoError)?;
                return Ok((ExportReport { frames, peak }, false));
            }
        }
    }
    writer.finalize()?;
    Ok((ExportReport { frames, peak }, true))
}
