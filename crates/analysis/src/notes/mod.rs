//! Notes heard in audio, for turning a recording into a pattern: one voice,
//! chords or a drum loop. Times are frames from the start of the samples.

mod chords;
pub mod config;
mod drums;
mod level;
mod melodic;
mod types;

pub use chords::chord_notes;
pub use drums::drum_hits;
pub use melodic::melodic_notes;
pub use types::{ChordOptions, DrumHit, DrumOptions, DrumPart, MelodicOptions};
