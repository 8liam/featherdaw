//! Request defaults, bass rhythm tables and motif weights.

pub(super) const DEFAULT_ARP_RATE: u32 = 2;
/// C4 to C6.
pub(super) const DEFAULT_ARP_RANGE: (u8, u8) = (60, 84);
/// C2.
pub(super) const DEFAULT_BASS_LOW: u8 = 36;
/// C5 to C6.
pub(super) const DEFAULT_MOTIF_RANGE: (u8, u8) = (72, 84);

// Bass tables are written for one 4/4 bar.
pub(super) const FIFTH: u8 = 7;
pub(super) const OCTAVE: u8 = 12;

/// Start step, length in steps, semitones above the root, velocity share.
pub(super) type BassHit = (u32, u32, u8, f32);

pub(super) const SUSTAIN: &[BassHit] = &[(0, 16, 0, 1.0)];
pub(super) const EIGHTHS: &[BassHit] = &[
    (0, 2, 0, 1.0),
    (2, 2, 0, 0.8),
    (4, 2, 0, 0.9),
    (6, 2, 0, 0.8),
    (8, 2, 0, 1.0),
    (10, 2, 0, 0.8),
    (12, 2, 0, 0.9),
    (14, 2, FIFTH, 0.8),
];
pub(super) const OFFBEAT: &[BassHit] = &[
    (2, 2, 0, 1.0),
    (6, 2, 0, 0.9),
    (10, 2, 0, 1.0),
    (14, 2, 0, 0.9),
];
pub(super) const OCTAVES: &[BassHit] = &[
    (0, 2, 0, 1.0),
    (2, 2, OCTAVE, 0.8),
    (4, 2, 0, 0.9),
    (6, 2, OCTAVE, 0.8),
    (8, 2, 0, 1.0),
    (10, 2, OCTAVE, 0.8),
    (12, 2, 0, 0.9),
    (14, 2, OCTAVE, 0.8),
];
pub(super) const SYNCOPATED: &[BassHit] = &[
    (0, 3, 0, 1.0),
    (3, 3, 0, 0.8),
    (6, 4, FIFTH, 0.9),
    (10, 2, 0, 0.8),
    (14, 2, OCTAVE, 0.8),
];
pub(super) const SUB808: &[BassHit] = &[(0, 7, 0, 1.0), (7, 3, 0, 0.9), (10, 6, 0, 1.0)];
/// 808 line: long root, a pickup and an octave jump that glides back down.
pub(super) const GLIDE808: &[BassHit] = &[
    (0, 6, 0, 1.0),
    (6, 4, 0, 0.85),
    (10, 3, OCTAVE, 0.9),
    (13, 3, 0, 0.85),
];
/// Drum and bass roller: root pulses with a fifth and octave turn.
pub(super) const ROLLING: &[BassHit] = &[
    (0, 3, 0, 1.0),
    (3, 3, 0, 0.8),
    (6, 2, OCTAVE, 0.85),
    (8, 3, 0, 0.95),
    (11, 3, FIFTH, 0.8),
    (14, 2, 0, 0.85),
];
/// Jerk stabs: short root hits on the one, its pickup and the off-beats.
pub(super) const STABS: &[BassHit] = &[
    (0, 1, 0, 1.0),
    (3, 1, 0, 0.8),
    (6, 1, OCTAVE, 0.85),
    (10, 1, 0, 0.9),
];

/// Steps before a chord change that a lead-in note takes.
pub(super) const APPROACH_STEPS: u32 = 2;
/// Velocity share of a lead-in note.
pub(super) const APPROACH_SHARE: f32 = 0.8;
/// Semitones a chromatic lead-in sits from the next root.
pub(super) const CHROMATIC: u8 = 1;
/// Kick grid values at or above this lock a bass hit.
pub(super) const KICK_LOCK_THRESHOLD: f32 = 0.5;
/// Longest note, in steps, a kick-locked or per-beat line holds.
pub(super) const LOCKED_MAX_STEPS: u32 = 8;
/// Busyness above which hits split into two, up to every hit at 1.0.
pub(super) const BUSY_FROM: f32 = 0.5;
/// Busyness below which hits are thinned out.
pub(super) const SPARSE_BELOW: f32 = 0.35;
/// Chance that the second half of a split hit jumps an octave.
pub(super) const OCTAVE_JUMP_CHANCE: f32 = 0.25;
/// Share of the requested velocity the loudest bass hit gets.
pub(super) const BASS_PEAK_SHARE: f32 = 0.95;
/// Most entries in a per-beat bass list or a kick grid.
pub const MAX_PATTERN_ENTRIES: usize = 64;
/// Steps in one beat.
pub(super) const BEAT_STEPS: u32 = 4;
/// Sixteenths in one 4/4 bar.
pub(super) const BAR_STEPS: u32 = 16;

/// Motif note lengths in steps; repeats weight the choice.
pub(super) const MOTIF_LENGTHS: &[u32] = &[2, 2, 2, 4, 4, 1, 3];
/// Moves in scale degrees; mostly steps, a few leaps.
pub(super) const MOTIF_MOVES: &[i64] = &[-1, -1, -1, 1, 1, 1, -2, 2, 0, 0, -4, 4];
/// Chance that a motif note inside a phrase half is a rest.
pub(super) const MOTIF_REST_CHANCE: f32 = 0.12;
/// Longest phrase, call plus response, in steps: two 4/4 bars.
pub(super) const PHRASE_STEPS: u32 = 32;
/// Steps of silence that close each call and response of 8 steps or more.
pub(super) const PHRASE_REST_STEPS: u32 = 2;
/// Halves shorter than this get no closing rest.
pub(super) const PHRASE_REST_MIN_HALF: u32 = 8;
/// A move of this many scale degrees or more is a leap, resolved next by a
/// step the other way.
pub(super) const LEAP_DEGREES: i64 = 3;
/// Onsets on multiples of this many steps are strong and take chord tones.
pub(super) const STRONG_STEPS: u32 = 4;
/// Share of the call's notes a response repeats before it varies.
pub(super) const RESPONSE_REPEAT_SHARE: f32 = 0.5;
/// Scale steps from a root to its third and fifth.
pub(super) const TRIAD_STEPS: [usize; 3] = [0, 2, 4];
