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

/// Motif note lengths in steps; repeats weight the choice.
pub(super) const MOTIF_LENGTHS: &[u32] = &[2, 2, 2, 4, 4, 1, 3];
/// Moves in scale degrees; mostly steps, a few leaps.
pub(super) const MOTIF_MOVES: &[i64] = &[-1, -1, 1, 1, -2, 2, 0, -4, 4];
/// Chance that a motif note after the first is a rest.
pub(super) const MOTIF_REST_CHANCE: f32 = 0.15;
