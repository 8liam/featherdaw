//! Constants of note detection.

/// Shortest note kept when none is set, in seconds.
pub const DEFAULT_MIN_NOTE_SECS: f64 = 0.06;
/// Quietest velocity of a found note.
pub const VELOCITY_MIN: f32 = 0.2;

/// Distance either side of a detected edge searched for where the sound
/// starts or stops, in seconds.
pub const EDGE_REACH_SECS: f64 = 0.04;
/// Share of a note's peak that counts as sounding.
pub const EDGE_LEVEL: f32 = 0.1;
/// Part of a note next to an edge its peak is taken from, in seconds.
pub const EDGE_PEAK_SECS: f64 = 0.06;
/// Window either side of a transient its rise is measured over, in seconds.
pub const ATTACK_WINDOW_SECS: f64 = 0.02;
/// Rise in level that makes a transient a new note on the same pitch.
pub const ATTACK_RISE: f32 = 1.5;
/// Pitch that stays this close to the key is not a bend, in semitones.
pub const BEND_MIN_SEMITONES: f32 = 0.05;

/// Most notes of a chord when none is set.
pub const DEFAULT_CHORD_VOICES: usize = 4;
/// Window chords are measured with, in seconds: tells semitones apart from
/// about C3 up.
pub const CHORD_FRAME_SECS: f32 = 0.3;
/// Hops per chord window.
pub const CHORD_HOP_FRACTION: usize = 4;
/// Lowest and highest key of a chord note, C2 to C7.
pub const CHORD_KEYS: std::ops::RangeInclusive<f32> = 35.5..=96.5;
/// Spectral peaks under this share of the strongest are ignored.
pub const CHORD_PEAK_FLOOR: f32 = 0.05;
/// Harmonics that count towards a note, itself included.
pub const CHORD_HARMONICS: usize = 8;
/// How near a peak must be to a harmonic, in semitones.
pub const CHORD_HARMONIC_FIT: f32 = 0.4;
/// How much of a note's level its second harmonic is taken to have; higher
/// ones have less in proportion.
pub const CHORD_HARMONIC_SHARE: f32 = 1.2;
/// A note weaker than this share of the chord's strongest is left out.
pub const CHORD_NOTE_FLOOR: f32 = 0.2;

/// Audio before and after a hit that is compared, in seconds.
pub const HIT_WINDOW_SECS: f64 = 0.09;
/// Shortest window a hit is measured over when the next one is close.
pub const HIT_MIN_WINDOW_SECS: f64 = 0.02;
/// A low hit this close to another transient is the same hit, in seconds.
pub const HIT_MERGE_SECS: f64 = 0.03;
/// A hit that adds less than this share of what sounds is measured whole:
/// in a fast roll every hit starts over the one before.
pub const HIT_MIN_ADDED: f32 = 0.1;
/// Low share that makes a hit a kick when nearly all of it is under the
/// body band's top: a kick whose pitch falls from high up.
pub const KICK_SWEEP_LOW_RATIO: f32 = 0.2;
/// See `KICK_SWEEP_LOW_RATIO`.
pub const KICK_SWEEP_LOW_BODY_RATIO: f32 = 0.9;
/// Share of the loop's usual hat level at which a kick also has a hat on it.
pub const HAT_LAYER_LEVEL: f32 = 0.5;
