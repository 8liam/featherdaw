//! Impulse responses: the blob format, file decoding, generated spaces, and
//! the resampling and stretching that fit them to the host rate. Everything
//! here allocates and runs off the audio thread.

use std::f64::consts::TAU;
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error::DecodeError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::config::{
    CONVOLVER_ID, FOLD_GAIN, MAX_FILE_SECONDS, STRETCH_DEFAULT, STRETCH_RANGE, Space,
};
use crate::config::CHANNELS;
use crate::{PluginError, ProcessorId, StateBlob};

/// Fraction of a generated impulse faded out at its end.
const TAIL_FADE: f64 = 0.05;
/// Natural log of 1000: a 60 dB fall.
const LN_1000: f64 = 6.907_755;
/// The right channel of a generated space hears reflections a little later.
const RIGHT_SPREAD: f64 = 1.07;
/// Seed offset of the right channel.
const RIGHT_SEED: u32 = 0x9e37_79b9;

/// What the convolver blob holds: an impulse file and the stretch factor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpulseSettings {
    /// Audio file played by the `Loaded file` impulse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// Time factor applied to every impulse, `STRETCH_RANGE`.
    #[serde(default = "default_stretch")]
    pub stretch: f64,
}

fn default_stretch() -> f64 {
    STRETCH_DEFAULT
}

impl Default for ImpulseSettings {
    fn default() -> Self {
        Self {
            file: None,
            stretch: STRETCH_DEFAULT,
        }
    }
}

impl ImpulseSettings {
    /// The settings a blob holds. An empty blob is the default.
    pub fn from_blob(blob: &StateBlob) -> Result<Self, PluginError> {
        if blob.0.is_empty() {
            return Ok(Self::default());
        }
        let settings: Self =
            serde_json::from_slice(&blob.0).map_err(|error| PluginError::InvalidState {
                id: ProcessorId::new(CONVOLVER_ID),
                reason: format!("expected impulse settings: {error}"),
            })?;
        Ok(settings.clamped())
    }

    /// The blob that saves these settings.
    pub fn to_blob(&self) -> StateBlob {
        let settings = self.clone().clamped();
        if settings == Self::default() {
            return StateBlob::default();
        }
        // A struct of a path and a number always serializes.
        StateBlob(serde_json::to_vec(&settings).unwrap_or_default())
    }

    fn clamped(mut self) -> Self {
        self.stretch = if self.stretch.is_finite() {
            self.stretch.clamp(STRETCH_RANGE.0, STRETCH_RANGE.1)
        } else {
            STRETCH_DEFAULT
        };
        self
    }
}

/// A decoded impulse at its own sample rate. Mono files fill both channels.
#[derive(Debug, Clone)]
pub(super) struct FileImpulse {
    pub rate: f64,
    pub channels: [Vec<f32>; CHANNELS],
}

impl FileImpulse {
    /// Reads and decodes `path`.
    pub(super) fn load(path: &Path) -> Result<Self, PluginError> {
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
        let mut channels: [Vec<f32>; CHANNELS] = Default::default();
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
            let count = decoded.spec().channels().count();
            if count == 0 {
                continue;
            }
            let next_rate = decoded.spec().rate();
            if rate != 0 && rate != next_rate {
                return Err(failed("sample rate changes within the audio track"));
            }
            rate = next_rate;
            let limit = (f64::from(rate) * MAX_FILE_SECONDS) as usize;
            decoded.copy_to_vec_interleaved(&mut interleaved);
            for frame in interleaved.chunks_exact(count) {
                if channels[0].len() >= limit {
                    break;
                }
                let fold: f32 = frame.iter().skip(CHANNELS).copied().map(finite).sum();
                let fold = fold * FOLD_GAIN;
                channels[0].push(finite(frame[0]) + fold);
                channels[1].push(finite(frame[1.min(count - 1)]) + fold);
            }
            if channels[0].len() >= limit {
                break;
            }
        }
        if rate == 0 || channels[0].is_empty() {
            return Err(failed("no audio frames"));
        }
        Ok(Self {
            rate: f64::from(rate),
            channels,
        })
    }

    /// The impulse at `rate`, `stretch` times longer, at unit energy.
    pub(super) fn fit(&self, rate: f64, stretch: f64) -> [Vec<f32>; CHANNELS] {
        let mut channels = self
            .channels
            .clone()
            .map(|channel| resample(&channel, self.rate, rate * stretch));
        normalize(&mut channels);
        channels
    }
}

/// Linear-interpolation resampling. An equal rate copies the input.
fn resample(input: &[f32], from: f64, to: f64) -> Vec<f32> {
    if (from - to).abs() < f64::EPSILON || input.len() < 2 {
        return input.to_vec();
    }
    let step = from / to;
    let length = ((input.len() - 1) as f64 / step).floor() as usize + 1;
    (0..length)
        .map(|index| {
            let position = index as f64 * step;
            let whole = position as usize;
            let fraction = (position - whole as f64) as f32;
            let near = input[whole];
            let far = input.get(whole + 1).copied().unwrap_or(near);
            near + (far - near) * fraction
        })
        .collect()
}

/// Scales both channels together to a mean energy of one. Silence stays.
fn normalize(channels: &mut [Vec<f32>; CHANNELS]) {
    let energy: f64 = channels
        .iter()
        .flatten()
        .map(|sample| f64::from(*sample).powi(2))
        .sum::<f64>()
        / CHANNELS as f64;
    if energy <= f64::MIN_POSITIVE {
        return;
    }
    let scale = (1.0 / energy.sqrt()) as f32;
    channels
        .iter_mut()
        .flatten()
        .for_each(|sample| *sample *= scale);
}

/// A generated space at `rate`, `stretch` times longer, at unit energy.
pub(super) fn generate(space: &Space, rate: f64, stretch: f64) -> [Vec<f32>; CHANNELS] {
    let mut channels = [0, 1].map(|channel| {
        let spread = if channel == 0 { 1.0 } else { RIGHT_SPREAD };
        let seed = if channel == 0 {
            space.seed
        } else {
            space.seed ^ RIGHT_SEED
        };
        tail(space, rate, stretch, spread, seed)
    });
    normalize(&mut channels);
    channels
}

fn tail(space: &Space, rate: f64, stretch: f64, spread: f64, seed: u32) -> Vec<f32> {
    let length = ((space.length * stretch * rate) as usize).max(1);
    let decay = space.decay * stretch;
    let attack = space.attack * stretch;
    let mut noise = Noise(seed.max(1));
    let mut low = 0.0_f64;
    let fade_start = length as f64 * (1.0 - TAIL_FADE);
    let mut samples: Vec<f32> = (0..length)
        .map(|index| {
            let t = index as f64 / rate;
            let progress = index as f64 / length as f64;
            let cutoff = space.bright.0 * (space.bright.1 / space.bright.0).powf(progress);
            let coef = 1.0 - (-TAU * cutoff.min(rate * 0.45) / rate).exp();
            low += coef * (noise.next() - low);
            let envelope = (-LN_1000 * t / decay).exp() * (1.0 - (-t / attack).exp());
            let fade = if (index as f64) < fade_start {
                1.0
            } else {
                (length as f64 - index as f64) / (length as f64 - fade_start)
            };
            (low * envelope * fade) as f32
        })
        .collect();
    for &(delay, gain) in space.early {
        let at = (delay * stretch * spread * rate) as usize;
        if let Some(sample) = samples.get_mut(at) {
            *sample += gain;
        }
    }
    samples
}

/// Deterministic white noise in -1..1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX) * 2.0 - 1.0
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
        id: ProcessorId::new(CONVOLVER_ID),
        reason: error.to_string(),
    }
}
