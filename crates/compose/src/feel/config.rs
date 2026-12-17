//! Metric weights, humanize defaults and the per-genre feel table.

use crate::chord::VoicingStyle::{Close, Spread};
use crate::genre::Genre;
use crate::melody::BassRhythm;

use super::types::ApproachStyle;
use super::types::ChordExtension::{self, Ninths, Sevenths};
use super::types::ChordRhythm::{Broken, Pumps, Stabs, Sustained};
use super::types::{Dynamics, GenreFeel};

/// Sixteenth steps in a 4/4 bar. Every rhythm table is written in this grid.
pub const STEPS_PER_BAR: u32 = 16;
/// Sixteenth steps in a beat.
pub const STEPS_PER_BEAT: u32 = 4;
/// Steps from beat 1 to beat 3, half a 4/4 bar.
pub(super) const HALF_BAR: u32 = 8;
/// Steps from one eighth to the next.
pub(super) const EIGHTH: u32 = 2;

/// Loudness share of each metric level: downbeat, backbeat, beat, offbeat,
/// sixteenth.
pub(super) const METRIC_WEIGHTS: [f32; 5] = [1.0, 0.94, 0.88, 0.76, 0.64];

/// Humanize used when a caller gives none and names no genre.
pub const SUBTLE_TIMING_TICKS: u32 = 2;
/// Velocity jitter used when a caller gives none and names no genre. Kept well
/// under the gap between metric levels so accents survive.
pub const SUBTLE_VELOCITY: f32 = 0.03;
/// Mixed into a seed so each part of one call humanizes differently.
pub const SALT: u64 = 0x2545_F491_4F6C_DD1D;

/// Dynamics used when no genre is named.
pub const NEUTRAL_DYNAMICS: Dynamics = Dynamics {
    peak: 0.9,
    floor: 0.25,
    accent_depth: 0.7,
};

const fn feel(
    dynamics: (f32, f32, f32),
    humanize: (u32, f32),
    chords: (ChordExtension, super::types::ChordRhythm, bool, u8),
    bass: (BassRhythm, ApproachStyle),
) -> GenreFeel {
    GenreFeel {
        dynamics: Dynamics {
            peak: dynamics.0,
            floor: dynamics.1,
            accent_depth: dynamics.2,
        },
        timing_ticks: humanize.0,
        velocity_jitter: humanize.1,
        extension: chords.0,
        chord_rhythm: chords.1,
        voicing: if chords.2 { Spread } else { Close },
        register_center: chords.3,
        bass_rhythm: bass.0,
        approach: bass.1,
    }
}

/// Dynamics (peak, floor, depth), humanize (ticks, velocity), chords
/// (extension, rhythm, spread voicing, register center), bass (rhythm,
/// approach).
pub(super) const fn genre_table(genre: Genre) -> GenreFeel {
    match genre {
        Genre::Lofi => feel(
            (0.82, 0.2, 0.8),
            (4, 0.04),
            (Ninths, Sustained, false, 62),
            (BassRhythm::Syncopated, ApproachStyle::Chromatic),
        ),
        Genre::Trap => feel(
            (0.95, 0.3, 0.75),
            (1, 0.03),
            (ChordExtension::None, Sustained, false, 64),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::House => feel(
            (0.92, 0.3, 0.65),
            (2, 0.03),
            (Sevenths, Stabs, false, 64),
            (BassRhythm::Offbeat, ApproachStyle::Chromatic),
        ),
        Genre::Techno => feel(
            (0.95, 0.35, 0.55),
            (1, 0.02),
            (ChordExtension::None, Pumps, false, 60),
            (BassRhythm::Offbeat, ApproachStyle::None),
        ),
        Genre::Drill => feel(
            (0.95, 0.3, 0.75),
            (1, 0.03),
            (ChordExtension::None, Sustained, false, 66),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::Pop => feel(
            (0.9, 0.3, 0.6),
            (2, 0.03),
            (ChordExtension::None, Pumps, false, 62),
            (BassRhythm::Eighths, ApproachStyle::Fifth),
        ),
        Genre::Cinematic => feel(
            (0.85, 0.15, 0.6),
            (3, 0.04),
            (ChordExtension::None, Sustained, true, 58),
            (BassRhythm::Sustain, ApproachStyle::None),
        ),
        Genre::Ambient => feel(
            (0.7, 0.15, 0.4),
            (4, 0.04),
            (Sevenths, Sustained, true, 62),
            (BassRhythm::Sustain, ApproachStyle::None),
        ),
        Genre::Rnb => feel(
            (0.85, 0.2, 0.75),
            (3, 0.04),
            (Ninths, Broken, false, 62),
            (BassRhythm::Syncopated, ApproachStyle::Chromatic),
        ),
        Genre::Dnb => feel(
            (0.95, 0.3, 0.7),
            (1, 0.03),
            (Sevenths, Sustained, false, 64),
            (BassRhythm::Rolling, ApproachStyle::Fifth),
        ),
        Genre::Jerk => feel(
            (0.95, 0.3, 0.75),
            (1, 0.03),
            (Sevenths, Sustained, false, 66),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::Plugg => feel(
            (0.9, 0.3, 0.7),
            (2, 0.03),
            (ChordExtension::None, Sustained, false, 68),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::Pluggnb => feel(
            (0.88, 0.25, 0.7),
            (2, 0.04),
            (Ninths, Broken, false, 64),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::Rage => feel(
            (0.97, 0.35, 0.7),
            (1, 0.02),
            (ChordExtension::None, Sustained, false, 64),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
        Genre::JerseyClub => feel(
            (0.95, 0.3, 0.7),
            (1, 0.03),
            (Sevenths, Stabs, false, 64),
            (BassRhythm::Syncopated, ApproachStyle::None),
        ),
        Genre::UkJerk => feel(
            (0.95, 0.3, 0.75),
            (1, 0.03),
            (ChordExtension::None, Sustained, false, 66),
            (BassRhythm::Glide808, ApproachStyle::Octave),
        ),
    }
}
