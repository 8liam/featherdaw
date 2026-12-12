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
    /// Sample class guess.
    pub class: SampleClass,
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
    /// Hi-hat.
    Hat,
    /// Crash, ride or other cymbal.
    Cymbal,
    /// Other percussion.
    Perc,
    /// Sustained low pitched sound.
    Bass,
    /// Pitched instrument or melody.
    Tonal,
    /// Voice.
    Vocal,
    /// Effect, riser, texture.
    Fx,
    /// Rhythmic loop.
    Loop,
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
