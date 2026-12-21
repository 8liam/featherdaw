//! Reelcut constants.

/// Registry id.
pub const STUTTER_ID: &str = "openstudio.stutter";
/// Menu name.
pub(super) const NAME: &str = "Reelcut";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const MIX: u32 = 0;
pub(super) const PATTERN: u32 = 1;
pub(super) const LENGTH: u32 = 2;
pub(super) const TRIGGER: u32 = 3;
pub(super) const SMOOTH: u32 = 4;
pub(super) const BASE_NOTE: u32 = 5;
pub(super) const HOLD: u32 = 6;
pub(super) const LATCH: u32 = 7;
pub(super) const VELOCITY: u32 = 8;

/// Parameter names.
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const PATTERN_NAME: &str = "Pattern";
pub(super) const LENGTH_NAME: &str = "Length";
pub(super) const TRIGGER_NAME: &str = "Trigger";
pub(super) const SMOOTH_NAME: &str = "Smooth";
pub(super) const BASE_NOTE_NAME: &str = "Base note";
pub(super) const HOLD_NAME: &str = "Hold";
pub(super) const LATCH_NAME: &str = "Latch";
pub(super) const VELOCITY_NAME: &str = "Velocity mix";

/// Switchable patterns, each a volume curve and a time curve.
pub const PATTERN_COUNT: usize = 16;
/// Pattern labels, one per slot.
pub(super) const PATTERN_LABELS: [&str; PATTERN_COUNT] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
/// Fewest and most points in one curve.
pub const MIN_POINTS: usize = 2;
pub const MAX_POINTS: usize = 64;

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
/// New instances start on the first unity slot, so they change nothing until
/// a pattern is picked or drawn.
pub(super) const PATTERN_DEFAULT: usize = 8;

/// Ranges and defaults.
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
/// Crossfade on time jumps and slew of the volume curve.
pub(super) const SMOOTH_RANGE: (f64, f64) = (0.0, 20.0);
pub(super) const SMOOTH_DEFAULT: f64 = 3.0;

/// MIDI notes routed to the slot pick patterns: the base note plays slot 1
/// and each key above it the next slot. C5 (60) by default, so C5 to D#6
/// cover the sixteen slots; the highest base still fits them below 128.
pub(super) const BASE_NOTE_RANGE: (f64, f64) = (0.0, (MIDI_KEYS - PATTERN_COUNT) as f64);
pub(super) const BASE_NOTE_DEFAULT: f64 = 60.0;
pub(super) const MIDI_KEYS: usize = 128;
/// What a note-on does to the cycle: keep following the song or the free
/// clock, or restart the pattern from its start on the note's frame.
pub(super) const HOLDS: [&str; 2] = ["Follow", "Restart"];
pub(super) const HOLD_FOLLOW: usize = 0;
pub(super) const HOLD_RESTART: usize = 1;
/// Notes held at once; a full list drops its oldest.
pub(super) const MAX_HELD: usize = 16;
/// Shortest crossfade when the playing pattern changes, so a switch never
/// clicks even with Smooth at 0.
pub(super) const SWITCH_FADE_MS: f64 = 2.0;

/// Tempo and meter used when the host sends none, or nonsense.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
pub(super) const FALLBACK_BEATS_PER_BAR: u8 = 4;
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Seconds of history the time curve can read back: one 4/4 bar at 30 BPM.
/// Allocated in `prepare` at the session rate, so no tempo change
/// allocates; longer bars read at most this far back.
pub(super) const WINDOW_SECONDS: f64 = 8.0;
/// A read position that moves more than this many frames in one frame is a
/// jump, and is crossfaded.
pub(super) const JUMP_FRAMES: f64 = 8.0;
