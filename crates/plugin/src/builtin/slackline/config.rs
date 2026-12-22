//! Slackline constants.

/// Registry id.
pub const SLACKLINE_ID: &str = "openstudio.slackline";
/// Menu name.
pub(super) const NAME: &str = "Slackline";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const TIME_SLOT: u32 = 0;
pub(super) const VOLUME_SLOT: u32 = 1;
pub(super) const LENGTH: u32 = 2;
pub(super) const TRIGGER: u32 = 3;
pub(super) const TIME_MIX: u32 = 4;
pub(super) const VOLUME_MIX: u32 = 5;
pub(super) const CROSSFADE: u32 = 6;
pub(super) const ATTACK: u32 = 7;
pub(super) const RELEASE: u32 = 8;
pub(super) const TIME_KEY: u32 = 9;
pub(super) const VOLUME_KEY: u32 = 10;
pub(super) const HOLD: u32 = 11;
pub(super) const LATCH: u32 = 12;
pub(super) const VELOCITY: u32 = 13;

/// Parameter names.
pub(super) const TIME_SLOT_NAME: &str = "Time slot";
pub(super) const VOLUME_SLOT_NAME: &str = "Volume slot";
pub(super) const LENGTH_NAME: &str = "Length";
pub(super) const TRIGGER_NAME: &str = "Trigger";
pub(super) const TIME_MIX_NAME: &str = "Time mix";
pub(super) const VOLUME_MIX_NAME: &str = "Volume mix";
pub(super) const CROSSFADE_NAME: &str = "Crossfade";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const TIME_KEY_NAME: &str = "Time key";
pub(super) const VOLUME_KEY_NAME: &str = "Volume key";
pub(super) const HOLD_NAME: &str = "Hold";
pub(super) const LATCH_NAME: &str = "Latch";
pub(super) const VELOCITY_NAME: &str = "Velocity mix";

/// Slots of each envelope type. Automation saves a slot as its share of the
/// range, so this can never change.
pub const SLOT_COUNT: usize = 36;
/// Slot labels.
pub(super) const SLOT_LABELS: [&str; SLOT_COUNT] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33",
    "34", "35", "36",
];
/// Fewest and most points in one curve.
pub const MIN_POINTS: usize = 2;
pub const MAX_POINTS: usize = 64;

/// Tension 1 bends a segment into `t^(2^TENSION_OCTAVES)`.
pub(super) const TENSION_OCTAVES: f64 = 3.0;
/// Below this a tension counts as straight.
pub(super) const TENSION_EPSILON: f64 = 1.0e-4;

/// Cycle lengths: label and length in bars.
pub(super) const LENGTHS: [(&str, f64); 4] = [
    ("1/2 bar", 0.5),
    ("1 bar", 1.0),
    ("2 bars", 2.0),
    ("4 bars", 4.0),
];
pub(super) const LENGTH_DEFAULT: usize = 1;

/// Trigger modes: follow the song position so cycles start on bars, or run
/// free from the moment playback starts.
pub(super) const TRIGGERS: [&str; 2] = ["Bar", "Free"];
pub(super) const TRIGGER_BAR: usize = 0;
pub(super) const TRIGGER_FREE: usize = 1;

/// What a note-on does to its envelope's cycle: keep following the song or
/// the free clock, or restart on the note's frame.
pub(super) const HOLDS: [&str; 2] = ["Follow", "Restart"];
pub(super) const HOLD_FOLLOW: usize = 0;
pub(super) const HOLD_RESTART: usize = 1;

/// Ranges and defaults.
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
/// Crossfade where the read position jumps.
pub(super) const CROSSFADE_RANGE: (f64, f64) = (0.0, 50.0);
pub(super) const CROSSFADE_DEFAULT: f64 = 4.0;
/// Time the volume takes to rise or fall over its full range.
pub(super) const ATTACK_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const ATTACK_DEFAULT: f64 = 2.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const RELEASE_DEFAULT: f64 = 5.0;

/// The keys that play slot 1 of each envelope; each key above plays the next
/// slot. The defaults put the volume slots right under the time slots, C1 to
/// B3 and C4 to B6 in FL's octaves, and the highest base fits them below 128.
const MIDI_KEYS: usize = 128;
pub(super) const KEY_RANGE: (f64, f64) = (0.0, (MIDI_KEYS - SLOT_COUNT) as f64);
pub(super) const VOLUME_KEY_DEFAULT: f64 = 12.0;
pub(super) const TIME_KEY_DEFAULT: f64 = 48.0;

/// Shortest fade when a slot, curve or volume mix changes, so a switch never
/// clicks even with every smoothing control at 0.
pub(super) const SWITCH_FADE_MS: f64 = 3.0;
/// Time a full turn of Time mix takes.
pub(super) const MIX_SLEW_MS: f64 = 10.0;

/// Tempo and meter used when the host sends none, or nonsense.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
pub(super) const FALLBACK_BEATS_PER_BAR: u8 = 4;
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Seconds of history the time curve can read back: four 4/4 bars at 40 BPM.
/// Allocated in `prepare` at the session rate, so no tempo change allocates;
/// slower songs read at most this far back.
pub(super) const WINDOW_SECONDS: f64 = 24.0;
/// A read position that moves this many frames more in one frame than in the
/// frame before is a jump, and is crossfaded.
pub(super) const JUMP_FRAMES: f64 = 8.0;
/// Read heads that can fade out at once.
pub(super) const MAX_FADING: usize = 8;
