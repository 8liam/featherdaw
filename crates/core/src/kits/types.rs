//! What a chop pattern plays.

use crate::edit::Edit;
use crate::time::Tick;

/// Which slice each hit plays. Shorter orders repeat.
#[derive(Debug, Clone, PartialEq)]
pub enum ChopOrder {
    /// The slices as they come in the loop.
    Original,
    /// These slices, from 0.
    Sequence(Vec<usize>),
    /// Random slices, never the same twice in a row, and the same ones for
    /// the same seed.
    Random {
        /// Picks the slices.
        seed: u64,
        /// Share of the hits that become a short roll, 0 to 1.
        roll_chance: f32,
    },
}

/// A hit played again and again until the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChopRoll {
    /// Hit it applies to, from 0.
    pub hit: usize,
    /// Times the slice plays.
    pub repeats: u32,
    /// Distance between the repeats, above 0.
    pub step: Tick,
    /// Pitch change from one repeat to the next, in semitones.
    pub semitones: f64,
}

/// A rhythm that plays the slices of a Loop Slicer.
#[derive(Debug, Clone, PartialEq)]
pub struct ChopPattern {
    /// Which slice each hit plays.
    pub order: ChopOrder,
    /// Start of each hit, ascending.
    pub hits: Vec<Tick>,
    /// Where the last hit ends, after every start.
    pub end: Tick,
    /// Semitones of each hit, repeated over the hits; empty for none.
    pub pitches: Vec<f64>,
    /// Rolls, by hit.
    pub rolls: Vec<ChopRoll>,
}

/// The edits of a chop pattern and what it plays.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenChops {
    /// Edits to apply as one step.
    pub edits: Vec<Edit>,
    /// Slice of each hit.
    pub slices: Vec<usize>,
    /// Notes written, counting every repeat of a roll.
    pub notes: usize,
}
