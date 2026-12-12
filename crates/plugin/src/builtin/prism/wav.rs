//! Importing a wavetable from one of the user's own audio files. The blob
//! stores a UTF-8 path or a `pack:/` reference. Every `FRAME_SIZE` samples
//! of the file are one frame; a file shorter than that is one cycle,
//! stretched to fit. Decoding happens in factory creation, on the UI thread.

use std::fs::File;
use std::path::{Path, PathBuf};

use studio_library::packs;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error::DecodeError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::config::{FRAME_SIZE, MAX_USER_FRAMES, PRISM_ID};
use super::tables::Wavetable;
use crate::{PluginError, ProcessorId, StateBlob};

/// Shown while no file is imported.
const NO_FILE: &str = "No wavetable imported";

/// The file name an imported wavetable came from, for display.
pub fn wavetable_name(blob: &StateBlob) -> String {
    match std::str::from_utf8(&blob.0) {
        Ok("") | Err(_) => NO_FILE.to_owned(),
        Ok(text) => Path::new(text).file_name().map_or_else(
            || text.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        ),
    }
}

/// The imported table a blob names, or none for an empty blob.
pub(super) fn load(blob: &StateBlob) -> Result<Option<Wavetable>, PluginError> {
    if blob.0.is_empty() {
        return Ok(None);
    }
    let text = std::str::from_utf8(&blob.0).map_err(|error| PluginError::InvalidState {
        id: ProcessorId::new(PRISM_ID),
        reason: format!("expected a UTF-8 wavetable path: {error}"),
    })?;
    let path = resolve(text)?;
    let samples = decode(&path)?;
    Ok(Some(Wavetable::from_cycles(&cycles(&samples))))
}

fn resolve(text: &str) -> Result<PathBuf, PluginError> {
    let Some(relative) = packs::relative_reference(Path::new(text)) else {
        return Ok(PathBuf::from(text));
    };
    packs::root()
        .and_then(|root| packs::resolve_reference(&root, relative))
        .ok_or_else(|| failed(format!("{text}: the pack file is missing")))
}

/// Splits mono samples into cycles of `FRAME_SIZE`.
pub(super) fn cycles(samples: &[f64]) -> Vec<Vec<f64>> {
    if samples.len() < FRAME_SIZE {
        let last = samples.len().saturating_sub(1).max(1) as f64;
        let cycle = (0..FRAME_SIZE)
            .map(|n| {
                let position = n as f64 / FRAME_SIZE as f64 * last;
                let index = position as usize;
                let a = samples.get(index).copied().unwrap_or(0.0);
                let b = samples.get(index + 1).copied().unwrap_or(a);
                a + (b - a) * position.fract()
            })
            .collect();
        return vec![cycle];
    }
    samples
        .as_chunks::<FRAME_SIZE>()
        .0
        .iter()
        .take(MAX_USER_FRAMES)
        .map(|frame| frame.to_vec())
        .collect()
}

/// Decodes a file to mono samples, channels averaged.
fn decode(path: &Path) -> Result<Vec<f64>, PluginError> {
    let source =
        File::open(path).map_err(|error| failed(format!("{}: {error}", path.display())))?;
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
        hint.with_extension(extension);
    }
    let stream = MediaSourceStream::new(Box::new(source), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(failed)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| failed("no audio track"))?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = &track.codec_params else {
        return Err(failed("missing audio codec parameters"));
    };
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(failed)?;
    let mut samples = Vec::new();
    let mut interleaved = Vec::<f32>::new();
    let limit = FRAME_SIZE * MAX_USER_FRAMES;
    while let Some(packet) = format.next_packet().map_err(failed)? {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(DecodeError(_)) => continue,
            Err(error) => return Err(failed(error)),
        };
        let channels = decoded.spec().channels().count();
        if channels == 0 {
            continue;
        }
        decoded.copy_to_vec_interleaved(&mut interleaved);
        samples.extend(interleaved.chunks_exact(channels).map(|frame| {
            let sum: f64 = frame
                .iter()
                .map(|&sample| {
                    if sample.is_finite() {
                        f64::from(sample.clamp(-1.0, 1.0))
                    } else {
                        0.0
                    }
                })
                .sum();
            sum / channels as f64
        }));
        if samples.len() >= limit {
            samples.truncate(limit);
            break;
        }
    }
    if samples.is_empty() {
        return Err(failed("no audio frames"));
    }
    Ok(samples)
}

fn failed(error: impl std::fmt::Display) -> PluginError {
    PluginError::CreateFailed {
        id: ProcessorId::new(PRISM_ID),
        reason: error.to_string(),
    }
}
