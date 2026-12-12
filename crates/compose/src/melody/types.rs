//! Requests for the melodic generators.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::config::DEFAULT_PATTERN_STEPS;

use crate::chord::Chord;
use crate::config::DEFAULT_VELOCITY;
use crate::theory::Key;

use super::config::*;

/// Order in which an arpeggio walks a chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArpMode {
    /// Low to high.
    #[default]
    Up,
    /// High to low.
    Down,
    /// Up then down, without repeating the ends.
    UpDown,
    /// Seeded random tones.
    Random,
}

/// An arpeggio over a progression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ArpRequest {
    /// Chords in order.
    pub chords: Vec<Chord>,
    /// Walking order.
    #[serde(default)]
    pub mode: ArpMode,
    /// How long each chord lasts.
    #[serde(default = "default_chord_steps")]
    pub steps_per_chord: u32,
    /// Length of each arpeggio note.
    #[serde(default = "default_arp_rate")]
    pub rate_steps: u32,
    /// Lowest MIDI key.
    #[serde(default = "default_arp_low")]
    pub low: u8,
    /// Highest MIDI key.
    #[serde(default = "default_arp_high")]
    pub high: u8,
    /// Note velocity.
    #[serde(default = "default_velocity")]
    pub velocity: f32,
    /// Used by `random` only.
    #[serde(default)]
    pub seed: u64,
}

/// A bass rhythm, written for one bar and repeated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BassRhythm {
    /// One note per bar.
    #[default]
    Sustain,
    /// Straight eighth notes.
    Eighths,
    /// Eighths between the beats, for house.
    Offbeat,
    /// Eighths jumping an octave.
    Octaves,
    /// Root and fifth off the grid.
    Syncopated,
    /// Long sparse notes, for 808 lines.
    Sub808,
}

/// A bassline from chord roots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BassRequest {
    /// Chords in order.
    pub chords: Vec<Chord>,
    /// Rhythm template.
    #[serde(default)]
    pub rhythm: BassRhythm,
    /// How long each chord lasts.
    #[serde(default = "default_chord_steps")]
    pub steps_per_chord: u32,
    /// Roots sit in the octave starting at this key.
    #[serde(default = "default_bass_low")]
    pub low: u8,
    /// Velocity of the loudest hit.
    #[serde(default = "default_velocity")]
    pub velocity: f32,
}

/// A short melody inside a scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MotifRequest {
    /// Scale to stay in.
    pub key: Key,
    /// Same seed, same melody.
    pub seed: u64,
    /// Length in steps.
    #[serde(default = "default_chord_steps")]
    pub steps: u32,
    /// Lowest MIDI key.
    #[serde(default = "default_motif_low")]
    pub low: u8,
    /// Highest MIDI key.
    #[serde(default = "default_motif_high")]
    pub high: u8,
    /// Note velocity.
    #[serde(default = "default_velocity")]
    pub velocity: f32,
}

fn default_chord_steps() -> u32 {
    DEFAULT_PATTERN_STEPS
}
fn default_arp_rate() -> u32 {
    DEFAULT_ARP_RATE
}
fn default_arp_low() -> u8 {
    DEFAULT_ARP_RANGE.0
}
fn default_arp_high() -> u8 {
    DEFAULT_ARP_RANGE.1
}
fn default_bass_low() -> u8 {
    DEFAULT_BASS_LOW
}
fn default_motif_low() -> u8 {
    DEFAULT_MOTIF_RANGE.0
}
fn default_motif_high() -> u8 {
    DEFAULT_MOTIF_RANGE.1
}
fn default_velocity() -> f32 {
    DEFAULT_VELOCITY
}
