//! Requests for the melodic generators.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::config::DEFAULT_PATTERN_STEPS;

use crate::chord::Chord;
use crate::config::DEFAULT_VELOCITY;
use crate::feel::ApproachStyle;
use crate::genre::Genre;
use crate::groove::Humanize;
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
    /// Picks `random` tones and humanize offsets.
    #[serde(default)]
    pub seed: u64,
    /// Genre whose dynamics and humanize to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Timing and velocity looseness; defaults to a subtle genre amount.
    #[serde(default)]
    pub humanize: Option<Humanize>,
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
    /// 808 line with octave jumps that glide (portamento), for trap and drill.
    Glide808,
    /// Rolling sixteenth-feel line with octave and fifth turns, for drum and bass.
    Rolling,
    /// Short organ or synth stabs on the root, for jerk sections without an 808.
    Stabs,
}

/// A bassline from chord roots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BassRequest {
    /// Chords in order.
    pub chords: Vec<Chord>,
    /// Rhythm template; defaults to the genre's, else sustain.
    #[serde(default)]
    pub rhythm: Option<BassRhythm>,
    /// How long each chord lasts.
    #[serde(default = "default_chord_steps")]
    pub steps_per_chord: u32,
    /// Roots sit in the octave starting at this key.
    #[serde(default = "default_bass_low")]
    pub low: u8,
    /// Velocity of the loudest hit.
    #[serde(default = "default_velocity")]
    pub velocity: f32,
    /// Genre whose rhythm, lead-in notes, dynamics and humanize to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Kick pattern to lock to: per-step values 0 to 1 (16 is one bar),
    /// repeated. Steps at 0.5 or more start a bass note held to the next one.
    #[serde(default)]
    pub kick: Option<Vec<f32>>,
    /// Per-beat notes in semitones above each chord root, null for a rest,
    /// repeated. Overrides the rhythm and the kick.
    #[serde(default)]
    pub beats: Option<Vec<Option<i8>>>,
    /// 0 sparse to 1 busy. Below 0.35 drops off-beat hits, above 0.5 adds
    /// offbeat notes and octave jumps.
    #[serde(default)]
    pub busyness: Option<f32>,
    /// Lead-in note before each chord change; defaults to the genre's, else none.
    #[serde(default)]
    pub approach: Option<ApproachStyle>,
    /// Seed for busyness choices and humanize.
    #[serde(default)]
    pub seed: u64,
    /// Timing and velocity looseness; defaults to a subtle genre amount.
    #[serde(default)]
    pub humanize: Option<Humanize>,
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
    /// Velocity of the loudest note.
    #[serde(default = "default_velocity")]
    pub velocity: f32,
    /// Chords under the melody. Strong beats land on their tones and the last
    /// note on a tone of the last chord. Without chords, the tonic triad.
    #[serde(default)]
    pub chords: Option<Vec<Chord>>,
    /// Steps each chord lasts.
    #[serde(default = "default_chord_steps")]
    pub steps_per_chord: u32,
    /// Genre whose dynamics and humanize to use.
    #[serde(default)]
    pub genre: Option<Genre>,
    /// Timing and velocity looseness; defaults to a subtle genre amount.
    #[serde(default)]
    pub humanize: Option<Humanize>,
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

impl ArpRequest {
    /// An arpeggio over `chords` with every option at its default.
    pub fn new(chords: Vec<Chord>) -> Self {
        Self {
            chords,
            mode: ArpMode::default(),
            steps_per_chord: default_chord_steps(),
            rate_steps: default_arp_rate(),
            low: default_arp_low(),
            high: default_arp_high(),
            velocity: default_velocity(),
            seed: 0,
            genre: None,
            humanize: None,
        }
    }
}

impl BassRequest {
    /// A bassline under `chords` with every option at its default.
    pub fn new(chords: Vec<Chord>) -> Self {
        Self {
            chords,
            rhythm: None,
            steps_per_chord: default_chord_steps(),
            low: default_bass_low(),
            velocity: default_velocity(),
            genre: None,
            kick: None,
            beats: None,
            busyness: None,
            approach: None,
            seed: 0,
            humanize: None,
        }
    }
}

impl MotifRequest {
    /// A motif in `key` with every option at its default.
    pub fn new(key: Key, seed: u64) -> Self {
        Self {
            key,
            seed,
            steps: default_chord_steps(),
            low: default_motif_low(),
            high: default_motif_high(),
            velocity: default_velocity(),
            chords: None,
            steps_per_chord: default_chord_steps(),
            genre: None,
            humanize: None,
        }
    }
}
