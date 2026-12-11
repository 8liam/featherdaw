//! Built-in template content.

use studio_plugin::builtin::{COMPRESSOR_ID, DRUMS_ID, EQ_ID, LIMITER_ID, REVERB_ID, SYNTH_ID};

/// Template names, as menus and MCP show them.
pub(super) const EMPTY_NAME: &str = "Empty";
pub(super) const BASIC_NAME: &str = "Basic with limiter";
pub(super) const TRAP_NAME: &str = "Trap";
pub(super) const HOUSE_NAME: &str = "House";
pub(super) const HIP_HOP_NAME: &str = "Hip hop";

/// GM drum keys the Drum Synth plays.
const KICK: u8 = 36;
const SNARE: u8 = 38;
const CLAP: u8 = 39;
const CLOSED_HAT: u8 = 42;
const OPEN_HAT: u8 = 46;

/// Steps in the one-bar beat pattern.
pub(super) const BEAT_STEPS: u32 = 16;
/// Bars the beat clip covers in the playlist.
pub(super) const BEAT_BARS: u64 = 4;
/// Velocity of every template note.
pub(super) const VELOCITY: f32 = 0.8;

/// Channel names and the mixer insert each one feeds.
pub(super) const DRUMS_CHANNEL: &str = "Drums";
pub(super) const BASS_CHANNEL: &str = "Bass";
pub(super) const DRUMS_INSERT: u16 = 1;
pub(super) const BASS_INSERT: u16 = 2;
pub(super) const DRUMS_PROCESSOR: &str = DRUMS_ID;
pub(super) const BASS_PROCESSOR: &str = SYNTH_ID;

/// Effects on the drums and bass inserts and on the master, in chain order.
pub(super) const DRUMS_EFFECTS: &[&str] = &[COMPRESSOR_ID];
pub(super) const BASS_EFFECTS: &[&str] = &[EQ_ID];
pub(super) const MASTER_EFFECTS: &[&str] = &[EQ_ID, LIMITER_ID];
/// Master chain of the basic template.
pub(super) const BASIC_MASTER_EFFECTS: &[&str] = &[LIMITER_ID];
/// Extra effect on the drums insert of the hip hop template.
pub(super) const HIP_HOP_DRUMS_EFFECTS: &[&str] = &[COMPRESSOR_ID, REVERB_ID];

/// A one-bar beat with a bass line, at a tempo and swing.
pub(super) struct Groove {
    pub tempo: f64,
    pub swing: f32,
    /// Drum key and the steps it plays.
    pub drums: &'static [(u8, &'static [u32])],
    /// Bass notes: first step, length in steps, key.
    pub bass: &'static [(u32, u32, u8)],
    /// Effects on the drums insert.
    pub drums_effects: &'static [&'static str],
}

pub(super) const TRAP: Groove = Groove {
    tempo: 140.0,
    swing: 0.0,
    drums: &[
        (KICK, &[0, 7, 10]),
        (CLAP, &[8]),
        (CLOSED_HAT, &[0, 2, 4, 6, 8, 10, 12, 13, 14, 15]),
    ],
    bass: &[(0, 6, 36), (7, 3, 36), (10, 6, 34)],
    drums_effects: DRUMS_EFFECTS,
};

pub(super) const HOUSE: Groove = Groove {
    tempo: 124.0,
    swing: 0.0,
    drums: &[
        (KICK, &[0, 4, 8, 12]),
        (CLAP, &[4, 12]),
        (CLOSED_HAT, &[1, 3, 5, 7, 9, 11, 13, 15]),
        (OPEN_HAT, &[2, 6, 10, 14]),
    ],
    bass: &[(2, 2, 45), (6, 2, 45), (10, 2, 43), (14, 2, 43)],
    drums_effects: DRUMS_EFFECTS,
};

pub(super) const HIP_HOP: Groove = Groove {
    tempo: 90.0,
    swing: 0.35,
    drums: &[
        (KICK, &[0, 7, 10]),
        (SNARE, &[4, 12]),
        (CLOSED_HAT, &[0, 2, 4, 6, 8, 10, 12, 14]),
    ],
    bass: &[(0, 4, 38), (7, 2, 38), (10, 4, 41)],
    drums_effects: HIP_HOP_DRUMS_EFFECTS,
};
