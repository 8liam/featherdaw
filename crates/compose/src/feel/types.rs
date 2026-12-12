//! Per-genre playing style: dynamics, timing and default part styles.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::chord::VoicingStyle;
use crate::melody::BassRhythm;

/// Where a step falls in the bar, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MetricLevel {
    /// Beat 1.
    Downbeat,
    /// Beats 2 and 4, where the snare lands.
    Backbeat,
    /// Beat 3.
    Beat,
    /// The "and" between beats.
    Offbeat,
    /// The sixteenths between eighths.
    Sixteenth,
}

/// Loudness shape of a genre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dynamics {
    /// Velocity of an accented downbeat, 0.0 ..= 1.0.
    pub peak: f32,
    /// Quietest velocity any generated note gets.
    pub floor: f32,
    /// How much weak steps drop against strong ones, 0.0 (flat) ..= 1.0.
    pub accent_depth: f32,
}

/// Extra chord tones stacked on plain triads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordExtension {
    /// Triads stay triads.
    #[default]
    None,
    /// Add the diatonic seventh.
    Sevenths,
    /// Add the diatonic seventh and ninth.
    Ninths,
}

/// How a chord part plays each chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordRhythm {
    /// Held for the whole chord.
    #[default]
    Sustained,
    /// Short syncopated hits, as house and garage stabs.
    Stabs,
    /// Eighths between the beats, ducking under the kick.
    Pumps,
    /// Chord tones one after another, a broken chord.
    Broken,
}

/// The note a bassline uses to lead into the next chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApproachStyle {
    /// No lead-in note.
    None,
    /// A semitone below or above the next root.
    #[default]
    Chromatic,
    /// The fifth of the current chord.
    Fifth,
    /// The next root an octave up.
    Octave,
}

/// How a genre is usually played.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GenreFeel {
    /// Loudness shape.
    pub dynamics: Dynamics,
    /// Largest humanize start offset, in ticks.
    pub timing_ticks: u32,
    /// Largest humanize velocity change.
    pub velocity_jitter: f32,
    /// Tones added to triads.
    pub extension: ChordExtension,
    /// Chord part rhythm.
    pub chord_rhythm: ChordRhythm,
    /// Chord voicing layout.
    pub voicing: VoicingStyle,
    /// MIDI key the middle of a chord voicing stays near.
    pub register_center: u8,
    /// Default bass rhythm.
    pub bass_rhythm: BassRhythm,
    /// Lead-in note before chord changes.
    pub approach: ApproachStyle,
}
