//! Engine constants.

pub use studio_core::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// Capacity of the UI to audio command ring.
pub const COMMAND_QUEUE_CAPACITY: usize = 1024;
/// Slots for replaced songs in the garbage ring.
pub const GARBAGE_SONG_SLOTS: usize = 16;
/// Slots for replaced or removed processors in the garbage ring.
pub const GARBAGE_PROCESSOR_SLOTS: usize = 64;
/// Capacity of the audio to UI garbage ring.
pub const GARBAGE_QUEUE_CAPACITY: usize =
    studio_core::MAX_VOICES + GARBAGE_SONG_SLOTS + GARBAGE_PROCESSOR_SLOTS;
/// Processor events (notes and parameter changes) queued for one block across
/// every processor. Later events are dropped.
pub const MAX_PENDING_EVENTS: usize = 4_096;
/// Scheduled instrument notes waiting for their note off.
pub const MAX_HELD_NOTES: usize = 1_024;
/// Items kept on the audio thread while the garbage ring is full.
pub const GARBAGE_HOLD_SLOTS: usize = 4;
/// Largest block rendered in one pass.
pub const MAX_BLOCK_FRAMES: usize = 512;
/// Longest delay a mixer path can get from plugin delay compensation. About
/// 340 ms at 48 kHz. Longer plugin latencies are only partly compensated.
pub const MAX_DELAY_COMPENSATION_FRAMES: usize = 16_384;
/// Delay lines every renderer starts with, so common latencies need no
/// allocation.
pub const DEFAULT_DELAY_LINES: usize = 16;
/// Longest delay of the lines every renderer starts with. About 43 ms at
/// 48 kHz. Longer delays get bigger lines from the UI thread.
pub const DEFAULT_DELAY_FRAMES: usize = 2_048;
/// Delay line counts are rounded up to a multiple of this, so adding or
/// removing one latent plugin rarely reallocates.
pub const DELAY_LINE_STEP: usize = 8;
/// Length of the crossfade when a compensation delay changes.
pub const DELAY_CROSSFADE_SECONDS: f64 = 0.010;
/// Delay line pools in flight between the UI and audio threads, each way.
pub const DELAY_RING_CAPACITY: usize = 4;
/// Interleaved output channels of `Renderer::render`.
pub const OUTPUT_CHANNELS: usize = 2;

/// Length of the fade applied when a voice is released.
pub const DECLICK_SECONDS: f64 = 0.002;
/// Ramp time of volume and pan changes.
pub const PARAM_SMOOTHING_SECONDS: f64 = 0.010;
/// Longest stretch played between two automation updates while a lane is
/// active. About 1.3 ms at 48 kHz.
pub const AUTOMATION_INTERVAL_FRAMES: usize = 64;
/// Most playlist clips that can sound at the same time.
pub const MAX_ACTIVE_CLIPS: usize = 256;
/// Preview slots: the current preview plus one fading out.
pub const PREVIEW_SLOTS: usize = 2;
/// Loop length of a pattern that reports none.
pub const EMPTY_PATTERN_TICKS: u64 =
    (studio_core::DEFAULT_PATTERN_STEPS / studio_core::STEPS_PER_BEAT * studio_core::PPQ) as u64;
/// Slack for rounding errors when ticks are turned into frames.
pub const FRAME_EPSILON: f64 = 1e-6;

/// Live command values above this read as true. Booleans travel as 0.0 or 1.0.
pub const TRUE_THRESHOLD: f32 = 0.5;
/// Semitones in an octave.
pub const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Cents in one semitone.
pub const CENTS_PER_SEMITONE: f64 = 100.0;
/// Position of the master strip in `RenderSong::mixer`.
pub const MASTER_TRACK: usize = 0;
/// Largest sample value of a 24-bit export.
pub const FULL_SCALE_24_BIT: f32 = 8_388_607.0;

/// How fast meters fall.
pub const METER_DECAY_DB_PER_SECOND: f32 = 40.0;
/// Meter values below this read as silence.
pub const METER_FLOOR: f32 = 1e-4;
/// Time constant of the RMS meters, in seconds.
pub const RMS_SECONDS: f32 = 0.3;
/// Share of the newest reading in the smoothed CPU load.
pub const CPU_LOAD_SMOOTHING: f32 = 0.1;
/// A callback gap longer than this many buffer periods counts as an xrun.
pub const XRUN_GAP_FACTOR: f64 = 1.5;

/// Pitch of the click on ordinary beats.
pub const METRONOME_BEAT_HZ: f32 = 1_000.0;
/// Pitch of the click on the first beat of a bar.
pub const METRONOME_BAR_HZ: f32 = 1_500.0;
/// Length of a click.
pub const METRONOME_CLICK_SECONDS: f64 = 0.030;
/// Peak level of a click.
pub const METRONOME_LEVEL: f32 = 0.5;
/// Time for a click to fall to about a third of its level.
pub const METRONOME_DECAY_SECONDS: f32 = 0.006;

/// Tail rendered past the end of an export in leave and wrap modes.
pub const EXPORT_TAIL_SECONDS: u32 = 1;

/// Device frames the driver can convert in one call when the device is not stereo.
pub const DRIVER_SCRATCH_FRAMES: usize = 8_192;
/// Side gain at the neutral stereo separation; separation adds to it.
pub(crate) const UNITY_SIDE_GAIN: f32 = 1.0;
/// Mid and side are the half sum and half difference of the two sides.
pub(crate) const MID_SIDE_HALF: f32 = 0.5;
/// Milliseconds in a second, for peak controller follower times.
pub const MILLIS_PER_SECOND: f32 = 1_000.0;
/// Keys one channel's arpeggiator can hold at once. More are ignored.
pub const MAX_ARP_KEYS: usize = 16;
/// Keys an arpeggio walks before octaves: held keys times the largest chord.
pub const MAX_ARP_POOL: usize = MAX_ARP_KEYS * 4;
/// Highest MIDI key an arpeggio plays; keys above are skipped.
pub(crate) const ARP_KEY_MAX: u8 = 127;
/// Frames a held arpeggio key may have left and still count as released.
/// Covers rounding between note and step lengths, so a chord never gets a
/// stray step at its end.
pub(crate) const ARP_END_SLACK_FRAMES: u64 = 16;

/// ITU-R BS.1770 stage one (high shelf) centre frequency, as libebur128.
pub(crate) const K_SHELF_HZ: f64 = 1_681.974_450_955_533;
/// Stage one shelf gain in dB.
pub(crate) const K_SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
/// Stage one shelf Q.
pub(crate) const K_SHELF_Q: f64 = 0.707_175_236_955_419_6;
/// Stage one shelf slope exponent for the band gain.
pub(crate) const K_SHELF_BAND_EXPONENT: f64 = 0.499_666_774_154_541_6;
/// BS.1770 stage two (high pass) corner frequency.
pub(crate) const K_HIGH_PASS_HZ: f64 = 38.135_470_876_024_44;
/// Stage two high pass Q.
pub(crate) const K_HIGH_PASS_Q: f64 = 0.500_327_037_323_877_3;
/// Offset of the loudness formula, so a 1 kHz sine reads its RMS level.
pub(crate) const LOUDNESS_OFFSET_DB: f64 = -0.691;
/// Gating block length and its step, in 100 ms sub-blocks.
pub(crate) const LOUDNESS_BLOCK_STEPS: usize = 4;
/// Sub-blocks per second (each 100 ms).
pub(crate) const LOUDNESS_STEPS_PER_SECOND: u32 = 10;
/// Absolute gate of integrated loudness.
pub(crate) const LOUDNESS_ABSOLUTE_GATE_LUFS: f64 = -70.0;
/// Relative gate below the absolutely gated loudness.
pub(crate) const LOUDNESS_RELATIVE_GATE_LU: f64 = -10.0;
/// Oversampling of the true-peak meter below `TRUE_PEAK_2X_RATE`.
pub(crate) const TRUE_PEAK_FACTOR_LOW: usize = 4;
/// Oversampling from `TRUE_PEAK_2X_RATE` up to `TRUE_PEAK_1X_RATE`.
pub(crate) const TRUE_PEAK_FACTOR_HIGH: usize = 2;
/// Rate from which the true-peak meter oversamples two times.
pub(crate) const TRUE_PEAK_2X_RATE: u32 = 96_000;
/// Rate from which the true-peak meter reads sample peaks.
pub(crate) const TRUE_PEAK_1X_RATE: u32 = 192_000;
/// Taps per phase of the true-peak interpolator.
pub(crate) const TRUE_PEAK_TAPS: usize = 12;
/// Seed of the export dither noise, so renders are repeatable.
pub(crate) const DITHER_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Frames between the values a note's expression curves send (under 3 ms at
/// 48 kHz). Closer steps could fill an instrument's event queue.
pub const CURVE_INTERVAL_FRAMES: u64 = 128;

/// Semitones a bend curve moves before it is sent again.
pub const CURVE_BEND_STEP: f32 = 0.005;

/// Pressure or timbre a curve moves before it is sent again.
pub const CURVE_UNIT_STEP: f32 = 0.002;
