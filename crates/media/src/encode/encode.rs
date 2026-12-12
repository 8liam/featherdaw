//! Encoders.

use std::path::Path;

use flacenc::component::BitRepr as _;
use flacenc::error::Verify as _;

use super::types::{EncodeFormat, FlacBits};
use crate::config::{
    FLAC_BLOCK_FRAMES, FLAC_NAME, FLAC_STREAMINFO_MIN_BLOCK, MP3_NAME, MP3_SAMPLE_RATES,
    OGG_MAX_SAMPLE_RATE, OGG_NAME,
};
use crate::error::MediaError;

/// Encodes interleaved `samples` (`channels` per frame, nominally -1 to 1)
/// and writes the file to `path`.
pub fn encode_file(
    path: &Path,
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    format: EncodeFormat,
) -> Result<(), MediaError> {
    let bytes = match format {
        EncodeFormat::Flac { bits } => flac(samples, channels, sample_rate, bits)?,
        EncodeFormat::Mp3 { kbps } => mp3(samples, channels, sample_rate, kbps)?,
        EncodeFormat::Ogg { quality } => ogg(samples, channels, sample_rate, quality)?,
    };
    std::fs::write(path, bytes)?;
    Ok(())
}

fn encoder_error(format: &'static str, reason: impl ToString) -> MediaError {
    MediaError::Encoder {
        format,
        reason: reason.to_string(),
    }
}

fn flac(
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    bits: FlacBits,
) -> Result<Vec<u8>, MediaError> {
    let full_scale = ((1_i64 << (bits.bits() - 1)) - 1) as f32;
    let ints: Vec<i32> = samples
        .iter()
        .map(|sample| (sample.clamp(-1.0, 1.0) * full_scale).round() as i32)
        .collect();
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| encoder_error(FLAC_NAME, error))?;
    let source = flacenc::source::MemSource::from_samples(
        &ints,
        usize::from(channels),
        bits.bits() as usize,
        sample_rate as usize,
    );
    let stream = flacenc::encode_with_fixed_block_size(&config, source, FLAC_BLOCK_FRAMES)
        .map_err(|error| encoder_error(FLAC_NAME, error))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| encoder_error(FLAC_NAME, error))?;
    let mut bytes = sink.into_inner();
    fix_min_block_size(&mut bytes);
    Ok(bytes)
}

/// FLAC's minimum block size leaves out the last block, which may be
/// shorter. flacenc counts it, and decoders that trust the field then stop
/// early, so the field is set to the fixed block size.
fn fix_min_block_size(bytes: &mut [u8]) {
    let min = FLAC_STREAMINFO_MIN_BLOCK..FLAC_STREAMINFO_MIN_BLOCK + 2;
    let max = FLAC_STREAMINFO_MIN_BLOCK + 2..FLAC_STREAMINFO_MIN_BLOCK + 4;
    if let Some(fixed) = bytes.get(max).map(<[u8]>::to_vec)
        && let Some(field) = bytes.get_mut(min)
    {
        field.copy_from_slice(&fixed);
    }
}

fn mp3(samples: &[f32], channels: u16, sample_rate: u32, kbps: u32) -> Result<Vec<u8>, MediaError> {
    if !MP3_SAMPLE_RATES.contains(&sample_rate) {
        return Err(MediaError::UnsupportedRate {
            format: MP3_NAME,
            rate: sample_rate,
            supported: rate_list(&MP3_SAMPLE_RATES),
        });
    }
    let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
        bitrate_kbps: kbps,
        vbr_quality: None,
    });
    encoder
        .push_pcm_f32(samples, channels, sample_rate)
        .map_err(|error| encoder_error(MP3_NAME, error))?;
    encoder.finish();
    let mut bytes = Vec::new();
    loop {
        match encoder.next_packet() {
            Ok(packet) => bytes.extend_from_slice(&packet),
            Err(rusty_mp3::Error::Eof) => break,
            Err(error) => return Err(encoder_error(MP3_NAME, error)),
        }
    }
    Ok(bytes)
}

fn ogg(
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    quality: f32,
) -> Result<Vec<u8>, MediaError> {
    let rate = oxivorbis::SampleRate::new(sample_rate).ok_or(MediaError::UnsupportedRate {
        format: OGG_NAME,
        rate: sample_rate,
        supported: format!("1 to {OGG_MAX_SAMPLE_RATE}"),
    })?;
    let channels = oxivorbis::Channels::new(channels)
        .ok_or_else(|| encoder_error(OGG_NAME, format!("{channels} channels")))?;
    let quality = oxivorbis::Quality::new(quality)
        .ok_or_else(|| encoder_error(OGG_NAME, format!("quality {quality} is outside -1 to 10")))?;
    let options = oxivorbis::Options::default().with_quality(quality);
    Ok(oxivorbis::encode_f32(samples, rate, channels, &options))
}

fn rate_list(rates: &[u32]) -> String {
    rates
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
