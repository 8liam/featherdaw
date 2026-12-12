//! Chord, voicing and progression types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config::{DEFAULT_CHORD_HIGH, DEFAULT_CHORD_LOW};
use crate::feel::{ChordExtension, ChordRhythm};
use crate::genre::Genre;
use crate::groove::Humanize;
use crate::note::ComposedNote;
use crate::theory::{Key, PitchClass};

/// The interval shape of a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Dominant7,
    Major7,
    Minor7,
    MinorMajor7,
    HalfDiminished7,
    Diminished7,
    Dominant9,
    Major9,
    Minor9,
}

impl ChordQuality {
    /// Every supported quality.
    pub const ALL: [Self; 15] = [
        Self::Major,
        Self::Minor,
        Self::Diminished,
        Self::Augmented,
        Self::Sus2,
        Self::Sus4,
        Self::Dominant7,
        Self::Major7,
        Self::Minor7,
        Self::MinorMajor7,
        Self::HalfDiminished7,
        Self::Diminished7,
        Self::Dominant9,
        Self::Major9,
        Self::Minor9,
    ];
}

/// A root and a quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Chord {
    /// The chord root, such as `D`.
    pub root: PitchClass,
    /// The interval shape.
    pub quality: ChordQuality,
}

/// How the tones are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VoicingStyle {
    /// Tones stacked as tightly as the chord allows.
    #[default]
    Close,
    /// Every second tone above the bass raised an octave.
    Spread,
}

/// Where and how to voice a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Voicing {
    /// Layout of the tones.
    pub style: VoicingStyle,
    /// Number of low tones moved up an octave. Wraps at the tone count.
    pub inversion: u8,
    /// Lowest allowed MIDI key.
    pub low: u8,
    /// Highest allowed MIDI key.
    pub high: u8,
}

impl Default for Voicing {
    fn default() -> Self {
        Self {
            style: VoicingStyle::Close,
            inversion: 0,
            low: DEFAULT_CHORD_LOW,
            high: DEFAULT_CHORD_HIGH,
        }
    }
}

/// One chord of a progression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProgressionStep {
    /// The numeral as written, such as `ii7`.
    pub numeral: String,
    /// The chord it stands for.
    pub chord: Chord,
    /// Chord symbol, such as `Dm7`.
    pub name: String,
}

/// A chord part to generate with `chord_part`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChordPartRequest {
    /// Chords in order.
    pub chords: Vec<Chord>,
    /// Key of the song. Needed for sevenths and ninths, which stay diatonic.
    #[serde(default)]
    pub key: Option<Key>,
    /// Genre whose extensions, voicing, register and rhythm to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Steps each chord lasts; 16 is one 4/4 bar.
    #[serde(default = "default_steps_per_chord")]
    pub steps_per_chord: u32,
    /// Range, inversion of the first chord and layout.
    #[serde(default)]
    pub voicing: Option<Voicing>,
    /// Move each chord to the nearest voicing of the next. Defaults to on.
    #[serde(default)]
    pub voice_leading: Option<bool>,
    /// How each chord plays; defaults to the genre's, else sustained.
    #[serde(default)]
    pub rhythm: Option<ChordRhythm>,
    /// Tones added to triads; defaults to the genre's, else none.
    #[serde(default)]
    pub extension: Option<ChordExtension>,
    /// Velocity of the loudest hit; defaults to the genre's dynamics.
    #[serde(default)]
    pub velocity: Option<f32>,
    /// Seed for humanize.
    #[serde(default)]
    pub seed: u64,
    /// Timing and velocity looseness; defaults to a subtle genre amount.
    #[serde(default)]
    pub humanize: Option<Humanize>,
}

impl ChordPartRequest {
    /// A request with every option at its default.
    pub fn new(chords: Vec<Chord>, steps_per_chord: u32) -> Self {
        Self {
            chords,
            key: None,
            genre: None,
            steps_per_chord,
            voicing: None,
            voice_leading: None,
            rhythm: None,
            extension: None,
            velocity: None,
            seed: 0,
            humanize: None,
        }
    }
}

/// What `chord_part` made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChordPart {
    /// The chords as played, with any added sevenths or ninths.
    pub chords: Vec<Chord>,
    /// MIDI keys of each chord, ascending.
    pub voicings: Vec<Vec<u8>>,
    /// The rhythm used.
    pub rhythm: ChordRhythm,
    /// Notes for `write_notes`.
    pub notes: Vec<ComposedNote>,
}

fn default_steps_per_chord() -> u32 {
    studio_core::config::DEFAULT_PATTERN_STEPS
}
