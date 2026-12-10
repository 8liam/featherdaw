//! Chord, voicing and progression types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config::{DEFAULT_CHORD_HIGH, DEFAULT_CHORD_LOW};
use crate::theory::PitchClass;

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
