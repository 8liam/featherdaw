//! Whole-song analysis types: the contract between the song analyzer and the
//! tools that rebuild a song in a reference's style.
//!
//! Times are in seconds from the start of the file. Musical positions are in
//! bars, beats and sixteenth steps of the detected beat grid. Pitch classes
//! are 0 to 11 with 0 = C. Every estimate carries a confidence from 0 to 1 so
//! a client knows which fields to trust and which to override.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Sixteenth steps in one bar of 4/4, the resolution of [`DrumGrid`].
pub const STEPS_PER_BAR: usize = 16;

/// Number of bands in [`BandLevels`].
pub const BAND_COUNT: usize = 6;

/// Everything the song analyzer reports about one audio file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SongAnalysis {
    /// Length of the file.
    pub duration_secs: f64,
    /// Sample rate the file was analyzed at.
    pub sample_rate: u32,
    /// Tempo of the beat grid.
    pub tempo: TempoInfo,
    /// Beat and bar positions.
    pub grid: BeatGrid,
    /// Global key, `None` when no key is clear (atonal or drums only).
    pub key: Option<KeyInfo>,
    /// Whole-file levels.
    pub loudness: LoudnessInfo,
    /// Whole-file band balance.
    pub bands: BandLevels,
    /// Spectral slope in dB per octave over 100 Hz to 10 kHz. Pop masters
    /// sit near -4.5; brighter mixes are closer to 0.
    pub tilt_db_per_octave: f32,
    /// Side to mid energy ratio, 0 is mono, about 0.3 is a wide mix.
    pub stereo_width: f32,
    /// One entry per bar of the grid.
    pub bars: Vec<BarInfo>,
    /// Contiguous sections that cover every bar.
    pub sections: Vec<SectionInfo>,
    /// Chord spans in time order, at most one chord per half bar.
    pub chords: Vec<ChordSpan>,
    /// The most repeated chord loop, `None` when no loop repeats.
    pub progression: Option<ProgressionLoop>,
    /// Typical one-bar drum pattern over the bars where drums play.
    pub drums: DrumGrid,
    /// Bass pitch per beat, `None` entries where the bass is silent or
    /// unclear. Index is the beat number from the first downbeat.
    pub bass: BassLine,
    /// How the sound behaves: sustained against percussive, brightness.
    pub texture: TextureInfo,
    /// Things the analyzer was unsure about, in plain words.
    pub warnings: Vec<String>,
}

/// Tempo with its confidence.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TempoInfo {
    /// Beats per minute.
    pub bpm: f32,
    /// 0 to 1.
    pub confidence: f32,
}

/// Beat and bar positions in seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BeatGrid {
    /// Beats per bar the grid assumes (4 unless detected otherwise).
    pub beats_per_bar: u8,
    /// Time of the first downbeat. Audio before it is a pickup.
    pub first_downbeat_secs: f64,
    /// Time of every beat from the first downbeat on.
    pub beat_times_secs: Vec<f64>,
    /// 0 to 1: how sure the analyzer is that bar lines fall on these downbeats.
    pub downbeat_confidence: f32,
}

/// Major or minor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Major (Ionian).
    Major,
    /// Natural minor (Aeolian).
    Minor,
}

/// A key: tonic pitch class and mode.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeyInfo {
    /// Tonic, 0 to 11 with 0 = C.
    pub tonic: u8,
    /// Major or minor.
    pub mode: Mode,
    /// 0 to 1.
    pub confidence: f32,
}

/// Levels of the whole file or of a section.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LoudnessInfo {
    /// Integrated loudness, `None` when the audio is too short or silent.
    pub integrated_lufs: Option<f32>,
    /// Sample peak.
    pub peak_dbfs: f32,
    /// RMS level.
    pub rms_dbfs: f32,
    /// Peak minus RMS. Heavily limited masters sit under 8 dB.
    pub crest_db: f32,
}

/// Energy in six fixed bands, in dB relative to the loudest band (so the
/// loudest is 0 and the rest are negative).
///
/// Bands: sub 20-60 Hz, bass 60-250 Hz, low mid 250-500 Hz, mid 500 Hz-2 kHz,
/// high mid 2-6 kHz, air 6-20 kHz.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BandLevels {
    /// 20 to 60 Hz.
    pub sub: f32,
    /// 60 to 250 Hz.
    pub bass: f32,
    /// 250 to 500 Hz.
    pub low_mid: f32,
    /// 500 Hz to 2 kHz.
    pub mid: f32,
    /// 2 to 6 kHz.
    pub high_mid: f32,
    /// 6 to 20 kHz.
    pub air: f32,
}

/// Features of one bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BarInfo {
    /// Bar number from 0 at the first downbeat.
    pub index: u32,
    /// Start of the bar.
    pub start_secs: f64,
    /// RMS level over the bar.
    pub rms_dbfs: f32,
    /// Energy relative to the loudest bar of the song, 0 to 1.
    pub energy: f32,
    /// Onsets per beat over the bar.
    pub onset_density: f32,
    /// Band balance of the bar.
    pub bands: BandLevels,
    /// Which parts seem to play in this bar.
    pub active: ActiveParts,
}

/// Which parts play, each 0 to 1 (how sure the analyzer is that it plays).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ActiveParts {
    /// Low-band transients on the beat grid.
    pub kick: f32,
    /// Mid-band noisy transients, usually on beats 2 and 4.
    pub snare: f32,
    /// High-band transients.
    pub hats: f32,
    /// Sustained energy under 250 Hz with a clear pitch.
    pub bass: f32,
    /// Sustained mid-band harmonic energy (pads, chords, keys).
    pub harmony: f32,
    /// A melodic line above the harmony.
    pub lead: f32,
}

/// What a section most likely is in the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SectionRole {
    /// Opening, usually sparse.
    Intro,
    /// Mid energy, groove without the full arrangement.
    Verse,
    /// Rising energy into a high-energy section.
    Build,
    /// Highest energy (chorus in songs, drop in dance music).
    Drop,
    /// Energy falls away, drums often drop out.
    Breakdown,
    /// Contrasting section that does not repeat.
    Bridge,
    /// Closing, energy falls.
    Outro,
}

/// A run of bars that belong together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SectionInfo {
    /// First bar.
    pub start_bar: u32,
    /// Number of bars.
    pub bar_count: u32,
    /// Start in seconds.
    pub start_secs: f64,
    /// Likely role.
    pub role: SectionRole,
    /// Sections that sound alike share a letter: A, B, C...
    pub group: String,
    /// Mean bar energy, 0 to 1.
    pub energy: f32,
    /// Mean of the bars' active parts.
    pub active: ActiveParts,
    /// Levels over the section.
    pub loudness: LoudnessInfo,
    /// Band balance over the section.
    pub bands: BandLevels,
    /// 0 to 1: how sure the analyzer is of the boundary at `start_bar`.
    pub confidence: f32,
}

/// Chord quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    Power,
}

/// One chord held over a stretch of beats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChordSpan {
    /// First beat, counted from the first downbeat.
    pub start_beat: u32,
    /// Length in beats.
    pub beats: u32,
    /// Root pitch class, 0 to 11.
    pub root: u8,
    /// Quality.
    pub quality: ChordQuality,
    /// Roman numeral relative to the global key, such as `VI` or `iv`.
    /// `None` when there is no key.
    pub numeral: Option<String>,
    /// 0 to 1.
    pub confidence: f32,
}

/// A chord loop that repeats through the song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProgressionLoop {
    /// Numerals joined by `-`, such as `i-VI-III-VII`, in the format the
    /// compose `chord_progression` tool parses.
    pub numerals: String,
    /// The loop's chords with root and quality, one per entry of `numerals`.
    pub chords: Vec<ChordSpan>,
    /// Beats each chord lasts in the loop.
    pub beats_per_chord: u32,
    /// How many times the loop occurs.
    pub repeats: u32,
    /// 0 to 1.
    pub confidence: f32,
}

/// A one-bar drum pattern at sixteenth resolution. Each value is 0 to 1:
/// the share of drum bars with a hit on that step, weighted by hit strength.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DrumGrid {
    /// Low-band hits (kick), [`STEPS_PER_BAR`] values.
    pub kick: Vec<f32>,
    /// Mid-band noisy hits (snare or clap), [`STEPS_PER_BAR`] values.
    pub snare: Vec<f32>,
    /// High-band hits (hats, shakers), [`STEPS_PER_BAR`] values.
    pub hats: Vec<f32>,
    /// Swing from 0 (straight) to 1 (full triplet feel) on off-beat sixteenths.
    pub swing: f32,
    /// Bars the grid was averaged over.
    pub bars_used: u32,
    /// 0 to 1.
    pub confidence: f32,
}

/// Bass pitch per beat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BassLine {
    /// One entry per beat of the grid: MIDI note, or `None` when silent or unclear.
    pub notes: Vec<Option<u8>>,
    /// Share of the beats that hold a note on an off-beat sixteenth or more
    /// than one note: 0 is root notes on the beat, near 1 is a busy line.
    pub busyness: f32,
    /// 0 to 1.
    pub confidence: f32,
}

/// How the song sounds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TextureInfo {
    /// Mean spectral centroid in Hz.
    pub centroid_hz: f32,
    /// 0 to 1: share of energy that is sustained rather than transient.
    pub sustain: f32,
    /// Onsets per second over the whole file.
    pub onset_rate: f32,
}
