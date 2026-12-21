//! Pitch classes, scale kinds and keys.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A note without an octave, 0 (C) to 11 (B). Reads and writes as a name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String")]
pub struct PitchClass(pub(super) u8);

/// A scale or mode. JSON uses `snake_case`, such as `harmonic_minor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
// Plain comments keep the names alone in the MCP schemas, which embed this
// enum many times.
#[allow(missing_docs)]
pub enum ScaleKind {
    // Ionian.
    Major,
    // Natural minor, Aeolian.
    Minor,
    // Minor with a raised sixth.
    Dorian,
    // Minor with a lowered second.
    Phrygian,
    // Major with a raised fourth.
    Lydian,
    // Major with a lowered seventh.
    Mixolydian,
    // Minor with a lowered second and fifth.
    Locrian,
    // Minor with a raised seventh.
    HarmonicMinor,
    // Minor with a raised sixth and seventh.
    MelodicMinor,
    // Five-note major.
    MajorPentatonic,
    // Five-note minor.
    MinorPentatonic,
    // Minor pentatonic plus the flat fifth.
    Blues,
}

/// A tonic and a scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Key {
    /// The tonic, such as `A` or `Bb`.
    pub root: PitchClass,
    /// The scale on that tonic.
    pub scale: ScaleKind,
}
