//! Genre and library entry types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::time::Bpm;

use crate::theory::{Key, ScaleKind};

/// A supported style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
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
    /// New jerk: sparse double-time drums around 190 BPM.
    Jerk,
    /// Plugg: soft bells, half-time bounce and long 808s.
    Plugg,
    /// Plugg with R&B chords and a softer pocket.
    Pluggnb,
    /// Rage: supersaw leads, distorted 808s and sparse hats.
    Rage,
    /// Jersey club: the five-kick bounce at 130 to 145 BPM.
    JerseyClub,
    /// UK jerk: jerk bounce at UK drill tempos.
    UkJerk,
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
    /// Mix targets.
    pub mix: MixTarget,
    /// Arrangement, sound and mix advice beyond the tables.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// How loud a genre's mix sits and what stays centered.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MixTarget {
    /// Integrated loudness of full sections, in LUFS.
    pub loudness_lufs: f32,
    /// Kick, snare, clap, 808 and lead vocal stay centered, as rap mixes keep
    /// them, whatever their sound class.
    pub center_core: bool,
}

/// A progression found by vibe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VibeMatch {
    /// Genre that lists the progression.
    pub genre: Genre,
    /// The progression.
    pub progression: ProgressionEntry,
}
