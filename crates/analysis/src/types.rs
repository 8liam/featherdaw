//! Public analysis types.

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::{PITCH_CLASS_NAMES, RELATIVE_MAJOR_SHIFT, RELATIVE_MINOR_SHIFT};

/// Everything known about one piece of audio. Every float is finite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    /// Length in seconds.
    pub duration_secs: f64,
    /// Frames per second the analysis ran at.
    pub sample_rate: u32,
    /// Sample peak in dBFS, floored at `config::DB_FLOOR`.
    pub peak_dbfs: f32,
    /// RMS over the whole signal in dBFS, floored at `config::DB_FLOOR`.
    pub rms_dbfs: f32,
    /// Approximate integrated loudness. `None` when shorter than one 400 ms block or silent.
    pub loudness_lufs: Option<f32>,
    /// Number of detected onsets (transients).
    pub onset_count: u32,
    /// Tempo, when the audio is long and rhythmic enough to have one.
    pub tempo: Option<TempoEstimate>,
    /// Musical key, when the audio holds pitched energy.
    pub key: Option<KeyEstimate>,
    /// One-shot or loop guess.
    pub playback: Playback,
    /// Sample class guess: from file and folder names when they name one, else from audio.
    pub class: SampleClass,
    /// Class guessed from the audio alone.
    #[serde(default = "SampleClass::unknown")]
    pub audio_class: SampleClass,
    /// Where `class` came from.
    #[serde(default)]
    pub class_source: ClassSource,
    /// Root pitch of a one-shot, when it holds a steady pitch. `None` for loops.
    #[serde(default)]
    pub root_pitch: Option<RootPitch>,
    /// Spectral and envelope features behind the class guess.
    pub features: SpectralFeatures,
}

/// A tempo guess.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoEstimate {
    /// Beats per minute, within `config::MIN_BPM..=config::MAX_BPM`.
    pub bpm: f32,
    /// 0 to 1. Height of the chosen autocorrelation peak against lag zero.
    pub confidence: f32,
}

impl TempoEstimate {
    /// This tempo halved or doubled until it lies within a factor of
    /// sqrt(2) of `prior`, the tempo the music is known to have. Fixes the
    /// octave errors of the autocorrelation, such as 95 for a 190 BPM song.
    /// A prior that is not positive and finite leaves the tempo as it is.
    pub fn folded_toward(self, prior: f32) -> TempoEstimate {
        if !(prior.is_finite() && prior > 0.0) {
            return self;
        }
        let mut bpm = self.bpm;
        while bpm > prior * std::f32::consts::SQRT_2 {
            bpm /= 2.0;
        }
        while bpm * std::f32::consts::SQRT_2 < prior {
            bpm *= 2.0;
        }
        TempoEstimate { bpm, ..self }
    }
}

/// One of the twelve pitch classes, C = 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PitchClass(pub u8);

impl PitchClass {
    /// Name with sharps, such as "F#".
    pub fn name(self) -> &'static str {
        PITCH_CLASS_NAMES[usize::from(self.0 % 12)]
    }
}

/// Major or minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Major (Ionian).
    Major,
    /// Natural minor (Aeolian).
    Minor,
}

/// A key guess.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KeyEstimate {
    /// Tonic.
    pub tonic: PitchClass,
    /// Major or minor.
    pub mode: Mode,
    /// 0 to 1. Pearson correlation of the chromagram with the winning profile.
    pub confidence: f32,
}

impl KeyEstimate {
    /// The relative key: A minor for C major, and back.
    pub fn relative(self) -> KeyEstimate {
        let (shift, mode) = match self.mode {
            Mode::Major => (RELATIVE_MINOR_SHIFT, Mode::Minor),
            Mode::Minor => (RELATIVE_MAJOR_SHIFT, Mode::Major),
        };
        KeyEstimate {
            tonic: PitchClass((self.tonic.0 + shift) % 12),
            mode,
            ..self
        }
    }
}

impl fmt::Display for KeyEstimate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mode = match self.mode {
            Mode::Major => "major",
            Mode::Minor => "minor",
        };
        write!(f, "{} {mode}", self.tonic.name())
    }
}

/// Whether the audio plays once or repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Playback {
    /// A single hit or phrase.
    OneShot,
    /// A rhythmic passage meant to repeat.
    Loop,
}

/// What kind of sample this sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleClass {
    /// Kick drum.
    Kick,
    /// Snare drum.
    Snare,
    /// Hand clap.
    Clap,
    /// Closed hi-hat.
    Hat,
    /// Open hi-hat.
    OpenHat,
    /// Crash, ride or other cymbal.
    Cymbal,
    /// Rimshot or side stick.
    Rim,
    /// Other percussion.
    Perc,
    /// Sustained low pitched sound.
    Bass,
    /// 808 bass: a long pitched low hit, often with a pitch glide.
    #[serde(rename = "808")]
    Bass808,
    /// Pitched instrument or melody.
    Tonal,
    /// Voice.
    Vocal,
    /// Group chant or shout.
    Chant,
    /// Effect, texture, impact.
    Fx,
    /// Build-up that grows towards its end.
    Riser,
    /// Rhythmic loop.
    Loop,
}

impl SampleClass {
    /// Placeholder for cache entries written before `audio_class` existed.
    pub fn unknown() -> SampleClass {
        SampleClass::Perc
    }
}

/// Where a sample's class came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassSource {
    /// A word in the file or folder name, such as "snares" or "open hat".
    Path,
    /// The audio classifier.
    #[default]
    Audio,
}

/// The steady pitch of a one-shot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RootPitch {
    /// Nearest MIDI note, 60 = C4 (the sampler's default root key).
    pub midi: u8,
    /// Note name with octave, such as "A1".
    pub name: String,
    /// Measured frequency in Hz.
    pub hz: f32,
    /// Offset from `midi` in cents, -50 to 50.
    pub cents: f32,
    /// 0 to 1. Share of the sounding part that holds this pitch, times its periodicity.
    pub confidence: f32,
}

/// Features summarized over the whole signal.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralFeatures {
    /// Energy-weighted mean spectral centroid in Hz.
    pub centroid_hz: f32,
    /// Frequency below which `config::ROLLOFF_FRACTION` of energy sits, in Hz.
    pub rolloff_hz: f32,
    /// Share of energy below `config::LOW_BAND_HZ`.
    pub low_band_ratio: f32,
    /// Share of energy between `config::LOW_BAND_HZ` and `config::BODY_BAND_HZ`.
    pub body_band_ratio: f32,
    /// Share of energy above `config::HIGH_BAND_HZ`.
    pub high_band_ratio: f32,
    /// Energy-weighted spectral flatness, 0 (pure tone) to 1 (white noise).
    pub flatness: f32,
    /// Seconds from the loudest point until the envelope falls by `config::DECAY_DROP_DB`.
    /// The time to the end of the audio when it never does.
    pub decay_secs: f32,
    /// Envelope level over the last stretch against its peak, 0 to 1.
    pub tail_ratio: f32,
    /// Strongest pitch class against the chroma mean, 1 for flat chroma.
    pub chroma_peakiness: f32,
    /// Seconds from the first sound to the loudest point. Late for risers and swells.
    #[serde(default)]
    pub peak_secs: f32,
    /// Mean level over the first quarter of the sound against the peak, 0 to 1. Low for risers.
    #[serde(default)]
    pub early_ratio: f32,
}

/// Counts from a folder batch.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchReport {
    /// Files analyzed in this run.
    pub analyzed: usize,
    /// Files whose result came from the cache.
    pub cached: usize,
    /// Files that failed, with the reason.
    pub failed: Vec<(PathBuf, String)>,
}

/// What happened to one file in a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOutcome {
    /// Analyzed now.
    Analyzed,
    /// Taken from the cache.
    Cached,
    /// Could not be analyzed.
    Failed,
}

/// Progress sent after each file of a batch.
#[derive(Debug, Clone, Copy)]
pub struct BatchProgress<'a> {
    /// Files finished, including this one.
    pub done: usize,
    /// Files in the batch.
    pub total: usize,
    /// File just finished.
    pub path: &'a std::path::Path,
    /// What happened to it.
    pub outcome: BatchOutcome,
    /// Its result, so a caller can build an index in one pass. `None` on failure.
    pub analysis: Option<&'a Analysis>,
}
