//! Note transform requests and results.

use crate::{Note, NoteId, Tick};

use super::scale::Scale;

/// Which note times a quantize moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuantizeParts {
    /// Starts move; lengths stay.
    #[default]
    Start,
    /// Ends move; starts stay.
    End,
    /// Lengths round to whole grid cells; starts stay.
    Length,
    /// Starts and ends both move.
    StartEnd,
}

/// Order in which a strum or arpeggio plays chord keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteDirection {
    /// Lowest key first.
    #[default]
    Up,
    /// Highest key first.
    Down,
    /// Up then down, without repeating the top and bottom keys.
    UpDown,
    /// Down then up, without repeating the top and bottom keys.
    DownUp,
}

/// Which way a flip mirrors notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlipAxis {
    /// Reverse in time inside the notes' span.
    #[default]
    Time,
    /// Mirror keys between the lowest and highest key.
    Pitch,
}

/// Odd or even note positions, counted by distinct start from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parity {
    /// The 1st, 3rd, 5th start and so on.
    Odd,
    /// The 2nd, 4th, 6th start and so on.
    Even,
}

/// Largest random change per note of a humanize. Zero leaves a property alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HumanizeAmount {
    /// Timing shift either way.
    pub timing: Tick,
    /// Velocity change either way, 0 to 1.
    pub velocity: f32,
    /// Pan change either way, 0 to 1.
    pub pan: f32,
    /// Fine pitch change either way, in cents.
    pub fine_pitch: f32,
}

/// One note transform. Each turns into one undo step.
#[derive(Clone, Debug, PartialEq)]
pub enum NoteOp {
    /// Move times toward the grid. `strength` and `swing` are percent; swing
    /// delays every second grid line by up to half a cell.
    Quantize {
        /// Grid cell.
        grid: Tick,
        /// Which times move.
        parts: QuantizeParts,
        /// How far times move, 0 to 100.
        strength: u8,
        /// Delay of odd grid lines, 0 to 100.
        swing: u8,
    },
    /// Random seeded changes per note; the same seed gives the same result.
    Humanize {
        /// Largest change of each property.
        amount: HumanizeAmount,
        /// Seed; the note id is mixed in so order does not matter.
        seed: u64,
    },
    /// Split each note into pieces whose lengths cycle through `lengths`
    /// (one length chops to a grid).
    Chop {
        /// Piece lengths, each at least two ticks.
        lengths: Vec<Tick>,
    },
    /// Merge notes on the same key that touch or overlap.
    Glue,
    /// Spread each chord (notes sharing a start) over `time`.
    Strum {
        /// Delay of the last chord note.
        time: Tick,
        /// Curve of the delays, -1 (fast then slow) to 1 (slow then fast).
        tension: f32,
        /// Velocity change of the last note, -1 to 1 of its velocity,
        /// following the same curve.
        velocity: f32,
        /// Key order: up or down (the bounce orders act as up and down).
        direction: NoteDirection,
    },
    /// Replace each chord with its keys played one after another until the chord ends.
    Arpeggiate {
        /// Time between arpeggio notes.
        step: Tick,
        /// Note length as a percent of `step`, 1 to 100.
        gate: u8,
        /// Key order.
        direction: NoteDirection,
        /// Octaves the pattern climbs, 1 to `NOTE_ARP_OCTAVES_MAX`.
        octaves: u8,
    },
    /// Stretch each note to the next start in the lane.
    Legato,
    /// Mirror in time or pitch.
    Flip {
        /// Which way.
        axis: FlipAxis,
    },
    /// Move each key to the nearest scale key.
    SnapToScale {
        /// Target scale.
        scale: Scale,
    },
    /// Fold keys into a range by octaves and clamp velocities.
    Limit {
        /// Lowest and highest key, inclusive.
        keys: Option<(u8, u8)>,
        /// Lowest and highest velocity, 0 to 1.
        velocity: Option<(f32, f32)>,
    },
}

/// Which notes a selection keeps. Empty fields keep every note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteFilter {
    /// Lowest and highest key, inclusive.
    pub keys: Option<(u8, u8)>,
    /// Lowest and highest velocity, inclusive.
    pub velocity: Option<(f32, f32)>,
    /// Odd or even starts among the notes left by the other fields.
    pub parity: Option<Parity>,
}

/// What a transform does to a lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteChanges {
    /// Notes that keep their id and get new values.
    pub replaced: Vec<Note>,
    /// New notes; their ids are placeholders until `note_change_edits` gives them real ones.
    pub added: Vec<Note>,
    /// Notes that go.
    pub removed: Vec<NoteId>,
}

impl NoteChanges {
    /// Whether the transform changes nothing.
    pub fn is_empty(&self) -> bool {
        self.replaced.is_empty() && self.added.is_empty() && self.removed.is_empty()
    }
}
