use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use studio_library::packs;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error::DecodeError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

use super::SAMPLER_ID;
use crate::config::CHANNELS;
use crate::{PluginError, ProcessorId, StateBlob};

const DEFAULT_SAMPLE: &[u8] =
    include_bytes!("../../../../../assets/packs/Instruments/Synth/Lead - Soft [A3].wav");

const DEFAULT_NAME: &str = "Lead - Soft [A3].wav";

/// The blob that points the Sampler at `path`. A file inside the packs root is
/// saved as a `pack:/` reference so the project survives a move of the app.
pub fn sample_blob(path: &Path) -> StateBlob {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let reference = packs::root()
        .and_then(|root| packs::reference_for(&root, &absolute))
        .unwrap_or(absolute);
    StateBlob(reference.to_string_lossy().into_owned().into_bytes())
}

/// The file name a Sampler blob plays, for display.
pub fn sample_name(blob: &StateBlob) -> String {
    let Ok(text) = std::str::from_utf8(&blob.0) else {
        return String::new();
    };
    if text.is_empty() {
        return DEFAULT_NAME.to_owned();
    }
    Path::new(text).file_name().map_or_else(
        || text.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The audio file a Sampler blob plays, with a `pack:/` reference
/// resolved; `None` for the built-in default sound.
pub fn sample_file(blob: &StateBlob) -> Option<PathBuf> {
    let text = std::str::from_utf8(&blob.0).ok()?;
    if text.is_empty() {
        return None;
    }
    sample_path(text).ok()
}

/// The file a blob names, with a `pack:/` reference resolved.
fn sample_path(text: &str) -> Result<PathBuf, PluginError> {
    let Some(relative) = packs::relative_reference(Path::new(text)) else {
        return Ok(PathBuf::from(text));
    };
    packs::root()
        .and_then(|root| packs::resolve_reference(&root, relative))
        .ok_or_else(|| failed(format!("{text}: the sample pack file is missing")))
}

/// Decodes the audio file at `path` to its rate and stereo frames.
pub(in crate::builtin) fn decode_file(
    path: &Path,
) -> Result<(f64, Vec<[f32; CHANNELS]>), PluginError> {
    let extension = path.extension().and_then(|value| value.to_str());
    let source =
        File::open(path).map_err(|error| failed(format!("{}: {error}", path.display())))?;
    let sample = Sample::decode(Box::new(source), extension)?;
    Ok((sample.rate, sample.frames))
}

pub(in crate::builtin) struct Sample {
    pub rate: f64,
    pub frames: Vec<[f32; CHANNELS]>,
}

impl Sample {
    /// Peak levels 0 to 1 in `columns` equal stretches, louder channel
    /// first, for an editor's sample display.
    pub(in crate::builtin) fn overview(&self, columns: usize) -> std::sync::Arc<[f32]> {
        let columns = columns.max(1);
        let length = self.frames.len();
        (0..columns)
            .map(|column| {
                let first = column * length / columns;
                let last = ((column + 1) * length / columns).max(first + 1).min(length);
                self.frames[first.min(length)..last]
                    .iter()
                    .flat_map(|frame| frame.iter())
                    .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
                    .min(1.0)
            })
            .collect()
    }

    pub(in crate::builtin) fn load(blob: &StateBlob) -> Result<Self, PluginError> {
        if blob.0.is_empty() {
            return Self::decode(Box::new(Cursor::new(DEFAULT_SAMPLE)), Some("wav"));
        }
        let path = std::str::from_utf8(&blob.0).map_err(|error| PluginError::InvalidState {
            id: ProcessorId::new(SAMPLER_ID),
            reason: format!("expected a UTF-8 sample path: {error}"),
        })?;
        let path = sample_path(path)?;
        let extension = path.extension().and_then(|value| value.to_str());
        let source =
            File::open(&path).map_err(|error| failed(format!("{}: {error}", path.display())))?;
        Self::decode(Box::new(source), extension)
    }

    fn decode(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Self, PluginError> {
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let stream = MediaSourceStream::new(source, Default::default());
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
        let mut frames = Vec::new();
        let mut interleaved = Vec::<f32>::new();
        let mut rate = 0;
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
            let next_rate = decoded.spec().rate();
            if rate != 0 && rate != next_rate {
                return Err(failed("sample rate changes within the audio track"));
            }
            rate = next_rate;
            decoded.copy_to_vec_interleaved(&mut interleaved);
            let extra = channels.saturating_sub(CHANNELS);
            let normalizer = 1.0 / (1.0 + extra as f32 * 0.5);
            frames.extend(interleaved.chunks_exact(channels).map(|frame| {
                let fold = if extra > 0 {
                    frame[CHANNELS..].iter().copied().map(finite).sum::<f32>() * 0.5
                } else {
                    0.0
                };
                [
                    (finite(frame[0]) + fold) * normalizer,
                    (finite(frame[1.min(channels - 1)]) + fold) * normalizer,
                ]
            }));
        }
        if rate == 0 || frames.is_empty() {
            return Err(failed("no audio frames"));
        }
        Ok(Self {
            rate: f64::from(rate),
            frames,
        })
    }
}

fn finite(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn failed(error: impl std::fmt::Display) -> PluginError {
    PluginError::CreateFailed {
        id: ProcessorId::new(SAMPLER_ID),
        reason: error.to_string(),
    }
}
