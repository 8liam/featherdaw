//! symphonia decoding.

use std::path::Path;

use studio_core::SampleBuffer;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::config::{
    DOWNMIX_EXTRA_GAIN, HEAD_MARGIN_FRAMES, MAX_OUTPUT_CHANNELS, MAX_RESERVED_FRAMES_PER_BYTE,
};
use crate::error::MediaError;
use crate::resample::resampler::resample;

/// Decodes a file to planar audio at `target_sample_rate`.
pub fn decode_file(path: &Path, target_sample_rate: u32) -> Result<SampleBuffer, MediaError> {
    decode(path, target_sample_rate, None)
}

/// `decode_file` that hands the first `seconds` to `on_head` as soon as they
/// are decoded, so a long file can start to play before it is read to its
/// end. The head holds the same samples the whole file starts with. It is
/// left out when the file ends within it.
pub fn decode_file_with_head(
    path: &Path,
    target_sample_rate: u32,
    seconds: u32,
    mut on_head: impl FnMut(SampleBuffer),
) -> Result<SampleBuffer, MediaError> {
    let head = Head {
        seconds,
        on_head: &mut on_head,
    };
    decode(path, target_sample_rate, Some(head))
}

/// The start of a file, for a listener that cannot wait for the rest.
struct Head<'a> {
    seconds: u32,
    on_head: &'a mut dyn FnMut(SampleBuffer),
}

impl Head<'_> {
    /// Hands over the head once `planes` hold it. Returns whether they did.
    fn take(
        &mut self,
        planes: &[Vec<f32>],
        rate: u32,
        target_rate: u32,
    ) -> Result<bool, MediaError> {
        let frames = self.seconds as usize * rate as usize;
        // The resampler pads what it is given with silence, which its last
        // frames would hear.
        let needed = frames + HEAD_MARGIN_FRAMES;
        if planes.first().is_none_or(|plane| plane.len() < needed) {
            return Ok(false);
        }
        let start = planes
            .iter()
            .map(|plane| plane[..needed].to_vec())
            .collect();
        let (mut start, rate) = at_rate(start, rate, target_rate)?;
        for plane in &mut start {
            plane.truncate(self.seconds as usize * rate as usize);
        }
        (self.on_head)(into_buffer(start, rate));
        Ok(true)
    }
}

/// Converts `planes` to `target_rate`, unless it is 0 or their own rate.
fn at_rate(
    planes: Vec<Vec<f32>>,
    rate: u32,
    target_rate: u32,
) -> Result<(Vec<Vec<f32>>, u32), MediaError> {
    if target_rate == 0 || target_rate == rate {
        return Ok((planes, rate));
    }
    Ok((resample(&planes, rate, target_rate)?, target_rate))
}

fn decode(
    path: &Path,
    target_sample_rate: u32,
    mut head: Option<Head<'_>>,
) -> Result<SampleBuffer, MediaError> {
    let mut format = open_format(path)?;
    let (track_id, params) = audio_track(format.as_ref())?;
    let expected = expected_frames(format.as_ref(), path);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())?;

    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut scratch: Vec<f32> = Vec::new();
    let mut source_rate = params.sample_rate.unwrap_or(0);
    while let Some(packet) = format.next_packet()? {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A damaged packet is skipped; the rest of the file is still usable.
            Err(SymphoniaError::DecodeError(error)) => {
                tracing::debug!(error, "skipped a damaged packet");
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let channels = decoded.spec().channels().count();
        if channels == 0 {
            continue;
        }
        source_rate = decoded.spec().rate();
        decoded.copy_to_vec_interleaved(&mut scratch);
        append_downmixed(&mut planes, &scratch, channels, expected);
        if let Some(waiting) = &mut head
            && waiting.take(&planes, source_rate, target_sample_rate)?
        {
            head = None;
        }
    }

    if source_rate == 0 || planes.first().is_none_or(Vec::is_empty) {
        return Err(MediaError::NoAudio);
    }
    let (planes, rate) = at_rate(planes, source_rate, target_sample_rate)?;
    Ok(into_buffer(planes, rate))
}

/// Opens a file and probes its container.
pub(crate) fn open_format(path: &Path) -> Result<Box<dyn FormatReader>, MediaError> {
    let file = std::fs::File::open(path)?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    Ok(symphonia::default::get_probe().probe(
        &hint,
        stream,
        FormatOptions::default(),
        MetadataOptions::default(),
    )?)
}

/// Id and codec parameters of the default audio track.
pub(crate) fn audio_track(
    format: &dyn FormatReader,
) -> Result<(u32, AudioCodecParameters), MediaError> {
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(MediaError::NoAudioTrack)?;
    match &track.codec_params {
        Some(CodecParameters::Audio(params)) => Ok((track.id, params.clone())),
        _ => Err(MediaError::NoAudioTrack),
    }
}

/// Frames the header says the default audio track holds, capped by the
/// file's size. Zero when unknown.
fn expected_frames(format: &dyn FormatReader, path: &Path) -> usize {
    let declared = format
        .default_track(TrackType::Audio)
        .and_then(|track| track.num_frames)
        .unwrap_or(0);
    let limit = std::fs::metadata(path)
        .map_or(0, |metadata| metadata.len())
        .saturating_mul(MAX_RESERVED_FRAMES_PER_BYTE);
    usize::try_from(declared.min(limit)).unwrap_or(0)
}

/// Appends interleaved audio to one or two planes. Extra channels are folded
/// equally into both sides. The first plane is given room for every plane
/// of `expected` frames, so `into_buffer` can join them without copying it.
fn append_downmixed(
    planes: &mut Vec<Vec<f32>>,
    interleaved: &[f32],
    channels: usize,
    expected: usize,
) {
    if planes.is_empty() {
        let count = channels.min(MAX_OUTPUT_CHANNELS);
        planes.push(Vec::with_capacity(expected.saturating_mul(count)));
        planes.resize_with(count, || Vec::with_capacity(expected));
    }
    let extra = channels.saturating_sub(MAX_OUTPUT_CHANNELS);
    let scale = 1.0 / (1.0 + DOWNMIX_EXTRA_GAIN * extra as f32);
    for (index, plane) in planes.iter_mut().enumerate() {
        // A stream that drops to mono midway repeats its only channel.
        let source = index.min(channels - 1);
        plane.extend(interleaved.chunks_exact(channels).map(|frame| {
            if extra == 0 {
                frame[source]
            } else {
                let folded: f32 = frame[MAX_OUTPUT_CHANNELS..].iter().sum();
                (frame[source] + folded * DOWNMIX_EXTRA_GAIN) * scale
            }
        }));
    }
}

/// Joins the planes one after another. The rest are appended to the
/// first, which has room for them when the header's frame count held.
fn into_buffer(planes: Vec<Vec<f32>>, sample_rate: u32) -> SampleBuffer {
    let channels = planes.len() as u16;
    let frames = planes.first().map_or(0, Vec::len);
    let mut planes = planes.into_iter();
    let mut data = planes.next().unwrap_or_default();
    for plane in planes {
        data.extend_from_slice(&plane);
    }
    SampleBuffer {
        sample_rate,
        channels,
        frames,
        data: data.into_boxed_slice(),
    }
}

#[cfg(test)]
mod tests;
