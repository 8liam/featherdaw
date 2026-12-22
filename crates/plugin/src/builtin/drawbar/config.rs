//! Drawbar constants.

pub const DRAWBAR_ID: &str = "openstudio.drawbar";
pub(super) const NAME: &str = "Drawbar";

/// Keys that can sound: every MIDI key, with no voice stealing.
pub(super) const KEYS: usize = 128;

/// Tonewheels in the bank, one per semitone, shared by every key.
pub(super) const WHEELS: usize = 91;
/// MIDI key of the lowest wheel: C1, the 16' pitch of the lowest manual C.
pub(super) const LOWEST_WHEEL_KEY: i32 = 24;
/// MIDI key of the highest wheel.
pub(super) const HIGHEST_WHEEL_KEY: i32 = LOWEST_WHEEL_KEY + WHEELS as i32 - 1;

/// Drawbars, lowest footage first, in semitones from the played key:
/// 16', 5 1/3', 8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1'.
pub(super) const DRAWBARS: usize = 9;
pub(super) const FOOTAGE_SEMITONES: [i32; DRAWBARS] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
/// The same footages as exact harmonics of the 16' pitch, for the editor
/// picture, so one cycle of it closes.
pub(super) const FOOTAGE_HARMONICS: [f64; DRAWBARS] =
    [1.0, 3.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0];
/// Highest drawbar position.
pub(super) const DRAWBAR_MAX: f64 = 8.0;
/// Each drawbar step below full is this many decibels quieter.
pub(super) const DRAWBAR_STEP_DB: f64 = 3.0;
/// Output of one wheel at full drawbar, before Level.
pub(super) const BUS_GAIN: f64 = 0.1;

/// Percussion harmonics in semitones from the played key: second (4') and
/// third (2 2/3').
pub(super) const PERC_SEMITONES: [i32; 2] = [12, 19];
/// The same harmonics against the 16' pitch, for the editor picture.
pub(super) const PERC_HARMONICS: [f64; 2] = [4.0, 6.0];
pub(super) const PERC_HARMONIC_LABELS: [&str; 2] = ["Second", "Third"];
pub(super) const PERC_DECAY_LABELS: [&str; 2] = ["Fast", "Slow"];
pub(super) const PERC_VOLUME_LABELS: [&str; 2] = ["Soft", "Normal"];
/// Time for the percussion to fall 60 dB, fast and slow.
pub(super) const PERC_DECAY_MS: [f64; 2] = [700.0, 2_500.0];
/// Percussion level, soft and normal, against a full drawbar.
pub(super) const PERC_LEVEL: [f64; 2] = [0.5, 1.0];

/// Key contact close time with no click and with full click.
pub(super) const CONTACT_MS: (f64, f64) = (6.0, 0.4);
/// Key contact open time.
pub(super) const RELEASE_MS: f64 = 8.0;
/// Click burst level at full Key Click, its decay, the band it sits in and
/// how much quieter the release click is.
pub(super) const CLICK_LEVEL: f64 = 0.1;
pub(super) const CLICK_MS: f64 = 4.0;
pub(super) const CLICK_BAND_HZ: (f64, f64) = (1_200.0, 6_000.0);
pub(super) const RELEASE_CLICK: f64 = 0.4;

/// Leakage at full setting: how much of a sounding wheel bleeds into its
/// neighbours and into the wheel four octaves away in the same compartment.
pub(super) const LEAK_LEVEL: f64 = 0.03;
pub(super) const COMPARTMENT_WHEELS: usize = 48;

/// Scanner modes: off, three vibratos and three choruses.
pub(super) const VIBRATO_LABELS: [&str; 7] = ["Off", "V1", "V2", "V3", "C1", "C2", "C3"];
/// The first chorus mode; chorus modes mix the dry signal back in.
pub(super) const FIRST_CHORUS: usize = 4;
/// Scanner delay swing either side for depths 1 to 3, in milliseconds.
pub(super) const SCAN_SWING_MS: [f64; 3] = [0.12, 0.24, 0.4];
/// Scanner centre delay.
pub(super) const SCAN_CENTRE_MS: f64 = 1.0;

/// Drive at which the preamp is fully saturated; below it the clean
/// signal is blended in, so 0 dB is clean.
pub(super) const MAX_DRIVE_DB: f64 = 30.0;
/// Offset into the preamp curve, for the even harmonics of a tube.
pub(super) const DRIVE_BIAS: f64 = 0.3;
/// Highest Tone cutoff as a fraction of the sample rate.
pub(super) const MAX_TONE: f64 = 0.45;
/// DC blocker cutoff after the preamp.
pub(super) const DC_HZ: f64 = 10.0;

pub(super) const SPEED_LABELS: [&str; 2] = ["Slow", "Fast"];
/// Speed value that spins fast.
pub(super) const FAST: f64 = 1.0;
/// Crossover between the drum (below) and the horn (above).
pub(super) const CROSSOVER_HZ: f64 = 800.0;
/// Horn: Doppler delay centre and swing, and amplitude swing.
pub(super) const HORN_CENTRE_MS: f64 = 1.2;
pub(super) const HORN_SWING_MS: f64 = 0.45;
pub(super) const HORN_AM: f64 = 0.55;
/// Drum: Doppler delay centre and swing, and amplitude swing.
pub(super) const DRUM_CENTRE_MS: f64 = 1.5;
pub(super) const DRUM_SWING_MS: f64 = 0.2;
pub(super) const DRUM_AM: f64 = 0.35;
/// A rotor slows down this much more gently than it speeds up.
pub(super) const BRAKE_RATIO: f64 = 1.4;

/// The highest wheel frequency as a fraction of the sample rate, and the
/// width of the fade below it.
pub(super) const WHEEL_LIMIT: f64 = 0.45;
pub(super) const WHEEL_FADE: f64 = 0.05;
/// Filter state below this is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;
/// A key's contact level below this counts as open.
pub(super) const SILENT: f64 = 1e-6;
/// Entries in the sine table, a power of two.
pub(super) const TABLE_SIZE: usize = 4_096;
/// Frames mixed at a time: wheel gains ramp linearly across one.
pub(super) const MIX_FRAMES: usize = 32;
/// Wheels spun side by side in one pass over a chunk. Each wheel's
/// rotation depends on its last sample, so several at once keep the CPU
/// busy while each one waits.
pub(super) const LANES: usize = 4;
/// Points in each editor curve.
pub(super) const CURVE_POINTS: usize = 200;
/// Seconds the rotor ramp picture spans.
pub(super) const RAMP_CURVE_SECONDS: f64 = 12.0;
