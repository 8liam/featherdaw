//! Genre and library entry types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::time::Bpm;

use crate::theory::{Key, ScaleKind};

/// A supported style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Genre {
    Lofi,
    Trap,
    House,
    Techno,
    Drill,
    Pop,
    Cinematic,
    Ambient,
    Rnb,
    Dnb,
}

/// A progression with the mode its numerals are written for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProgressionEntry {
    /// Numerals such as `i-VI-III-VII`.
    pub numerals: String,
    /// Mode to parse the numerals in.
    pub scale: ScaleKind,
    /// Mood words, such as `dark` or `chill`.
    pub vibes: Vec<String>,
}

/// Starting points for a genre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GenreProfile {
    /// The genre described.
    pub genre: Genre,
    /// Slowest usual tempo.
    #[schemars(with = "f64")]
    pub bpm_min: Bpm,
    /// Fastest usual tempo.
    #[schemars(with = "f64")]
    pub bpm_max: Bpm,
    /// A safe tempo to start with.
    #[schemars(with = "f64")]
    pub bpm_default: Bpm,
    /// Common keys.
    pub keys: Vec<Key>,
    /// Common progressions.
    pub progressions: Vec<ProgressionEntry>,
}

/// A progression found by vibe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VibeMatch {
    /// Genre that lists the progression.
    pub genre: Genre,
    /// The progression.
    pub progression: ProgressionEntry,
}
