//! Importing wavetables from the user's own audio files, one per
//! oscillator, for Prism and Wavetable. The blob stores a UTF-8 path or `pack:/` reference that both
//! oscillators share (the original format, still written when they match),
//! or a JSON object `{"a": path, "b": path}` when they differ. Every
//! `FRAME_SIZE` samples of a file are one frame; a file shorter than that is
//! one cycle, stretched to fit. Decoding happens in factory creation, on the
//! UI thread. A file that cannot be read leaves its oscillator on the first
//! built-in table and keeps the reference, so a project survives a missing
//! file.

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

use serde::{Deserialize, Serialize};

use super::{PRISM_ID, WAVETABLE_ID, prism, wavetable};
use crate::{ParamId, PluginError, ProcessorId, ProcessorState, StateBlob};

/// Oscillators that import their own file: the first two of either synth.
pub(super) const IMPORTED: usize = 2;
/// Samples in one frame of a file, the usual single-cycle convention.
const FRAME_SIZE: usize = 2_048;
/// Most frames read from a file.
const MAX_FRAMES: usize = 256;

/// Single cycles of `FRAME_SIZE` samples each, one per frame of a file.
pub(super) type Cycles = Vec<Vec<f64>>;

/// Shown while no file is imported.
const NO_FILE: &str = "No wavetable imported";
/// First byte of the per-oscillator form. No path starts with it.
const OBJECT_START: u8 = b'{';

/// The wavetable file each oscillator of Prism (A then B) or Wavetable (1
/// then 2) imports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrismWavetables {
    /// The first oscillator's file: a path or `pack:/` reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a: Option<String>,
    /// The second oscillator's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<String>,
}

impl PrismWavetables {
    /// Reads a blob: empty, one shared path, or the per-oscillator object.
    pub fn from_blob(blob: &StateBlob) -> Result<Self, PluginError> {
        if blob.0.first() == Some(&OBJECT_START) {
            return serde_json::from_slice(&blob.0).map_err(invalid);
        }
        let text = std::str::from_utf8(&blob.0)
            .map_err(|error| invalid(format!("expected a UTF-8 wavetable path: {error}")))?;
        let shared = (!text.is_empty()).then(|| text.to_owned());
        Ok(Self {
            a: shared.clone(),
            b: shared,
        })
    }

    /// The blob: the original single-path form while both oscillators share
    /// a file (or neither has one), the object otherwise.
    pub fn to_blob(&self) -> StateBlob {
        if self.a == self.b {
            return StateBlob(self.a.clone().unwrap_or_default().into_bytes());
        }
        StateBlob(serde_json::to_vec(self).unwrap_or_default())
    }

    /// The file of oscillator `index` (0 is A).
    pub fn file(&self, index: usize) -> Option<&str> {
        [&self.a, &self.b]
            .get(index)
            .and_then(|file| file.as_deref())
    }

    /// The file of oscillator `index`, for changing it.
    pub fn file_mut(&mut self, index: usize) -> Option<&mut Option<String>> {
        [&mut self.a, &mut self.b].into_iter().nth(index)
    }
}

fn invalid(error: impl std::fmt::Display) -> PluginError {
    PluginError::InvalidState {
        id: ProcessorId::new(PRISM_ID),
        reason: error.to_string(),
    }
}

/// The parameter that makes each oscillator of `processor` play its file,
/// and the value that does it. `None` for processors without wavetable files.
fn file_params(processor: &str) -> Option<([ParamId; IMPORTED], f64)> {
    match processor {
        PRISM_ID => Some(prism::FILE_PARAMS),
        WAVETABLE_ID => Some(wavetable::FILE_PARAMS),
        _ => None,
    }
}

/// Whether oscillators of `processor` can import a wavetable file.
pub fn imports_wavetables(processor: &str) -> bool {
    file_params(processor).is_some()
}

/// The file name oscillator `oscillator` imports, for display.
pub fn wavetable_name(blob: &StateBlob, oscillator: usize) -> String {
    let tables = PrismWavetables::from_blob(blob).unwrap_or_default();
    match tables.file(oscillator) {
        None => NO_FILE.to_owned(),
        Some(text) => Path::new(text).file_name().map_or_else(
            || text.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        ),
    }
}

/// Points one oscillator (or, with `None`, both) of a Prism or Wavetable
/// state at a wavetable file, or clears it with `None`. Loading a file also
/// makes the oscillator play it; other parameters keep their values.
pub fn set_wavetable(
    processor: &str,
    state: &mut ProcessorState,
    oscillator: Option<usize>,
    file: Option<String>,
) -> Result<(), PluginError> {
    let (params, plays_file) =
        file_params(processor).ok_or_else(|| invalid("no wavetable files"))?;
    let mut tables = PrismWavetables::from_blob(&state.blob)?;
    let targets = match oscillator {
        Some(index) if index < IMPORTED => index..index + 1,
        Some(index) => return Err(invalid(format!("no oscillator {index}"))),
        None => 0..IMPORTED,
    };
    for index in targets {
        if let Some(slot) = tables.file_mut(index) {
            slot.clone_from(&file);
        }
        if file.is_some() {
            state.set_param(params[index], Some(plays_file));
        }
    }
    state.blob = tables.to_blob();
    Ok(())
}

/// Decodes a wavetable file, so a caller can refuse a bad one up front.
pub fn check_wavetable(path: &Path) -> Result<(), PluginError> {
    let text = path.to_string_lossy();
    decode(&resolve(&text)?).map(|_| ())
}

/// The frames each oscillator imports. A file that cannot be read gives
/// none, so that oscillator plays a built-in table.
pub(super) fn load(blob: &StateBlob) -> Result<[Option<Cycles>; IMPORTED], PluginError> {
    let tables = PrismWavetables::from_blob(blob)?;
    let read = |file: Option<&str>| {
        let path = resolve(file?).ok()?;
        let samples = decode(&path).ok()?;
        Some(cycles(&samples))
    };
    Ok(std::array::from_fn(|index| read(tables.file(index))))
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
fn cycles(samples: &[f64]) -> Cycles {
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
        .take(MAX_FRAMES)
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
    let limit = FRAME_SIZE * MAX_FRAMES;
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
