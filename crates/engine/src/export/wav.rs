//! WAV export.

use std::path::Path;

use studio_core::time::frames_per_tick;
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

    let body = (song.song_length.0 as f64 * frames_per_tick(sample_rate, song.tempo)).ceil() as u64;
    let frames = body + u64::from(sample_rate) * u64::from(EXPORT_TAIL_SECONDS);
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
    let mut left = frames;
    while left > 0 {
        let now = left.min(MAX_BLOCK_FRAMES as u64);
        let part = &mut block[..now as usize * OUTPUT_CHANNELS];
        renderer.render(part);
        for &sample in part.iter() {
            peak = peak.max(sample.abs());
            writer.write_sample((sample.clamp(-1.0, 1.0) * full_scale).round() as i32)?;
        }
        handle.collect_garbage();
        left -= now;
    }
    writer.finalize()?;
    Ok(ExportReport { frames, peak })
}
