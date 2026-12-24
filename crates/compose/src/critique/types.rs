//! What goes into and comes out of a critique.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::note::ComposedNote;

/// What a lane plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LaneRole {
    /// Hits without a pitch that matters.
    Drum,
    /// A one-shot, chop or riser whose key says nothing about its pitch.
    Effect,
    /// The low end: 808 or bass.
    Bass,
    /// Everything else with a pitch.
    Melodic,
}

/// One lane to read.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    /// What it plays.
    pub role: LaneRole,
    /// Its notes by start.
    pub notes: Vec<ComposedNote>,
}

/// Lengths of the pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    /// Ticks of a beat.
    pub beat: u64,
    /// Ticks of a bar.
    pub bar: u64,
    /// Ticks of the pattern.
    pub length: u64,
}

/// How a lane moves in time and velocity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rhythm {
    /// Onsets per bar; a chord counts once.
    pub onsets_per_bar: f32,
    /// One string per bar: x starts, - holds, . rests, four per beat.
    pub grid: Vec<String>,
    /// Share of onsets that fall off the beat.
    pub off_beat: f32,
    /// Share of the pattern where nothing sounds.
    pub rest_share: f32,
    /// Bars that repeat an earlier bar note for note, of those with notes.
    pub repeated_bars: f32,
    /// Loudest minus quietest velocity.
    pub velocity_spread: f32,
    /// Different note lengths, to a sixteenth of a beat.
    pub lengths: usize,
}

/// How the top line of a lane moves in pitch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Contour {
    /// Lowest and highest key, chords included.
    pub range: (u8, u8),
    /// Most notes that start together.
    pub voices: usize,
    /// Semitones between top notes, in order, bars split by |.
    pub intervals: String,
    /// Share of moves by one or two semitones.
    pub steps: f32,
    /// Share of moves that stay on the note.
    pub repeats: f32,
    /// Share of moves wider than a fifth.
    pub leaps: f32,
    /// Longest run of steps in one direction.
    pub longest_run: usize,
}

/// Two notes a semitone or a minor ninth apart that sound together.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Clash {
    /// Index of the first lane in the request.
    pub lane_a: usize,
    /// Key it plays.
    pub key_a: u8,
    /// Index of the second lane.
    pub lane_b: usize,
    /// Key it plays.
    pub key_b: u8,
    /// First tick both sound.
    pub start: u64,
    /// Ticks both sound.
    pub ticks: u64,
}
