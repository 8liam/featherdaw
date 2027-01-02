//! Filament constants: labels, sizes and tuning numbers.

pub const FILAMENT_ID: &str = "openstudio.filament";
pub(super) const NAME: &str = "Filament";

/// Partials per voice.
pub(super) const MAX_PARTIALS: usize = 512;
/// Most unison copies of a voice.
pub(super) const MAX_UNISON: usize = 8;
/// Voices sounding at once.
pub(super) const VOICES: usize = 16;
/// LFOs per voice.
pub(super) const LFOS: usize = 2;
/// Rows of the modulation matrix.
pub(super) const MOD_SLOTS: usize = 6;
/// Points of the drawn partial filter.
pub(super) const SHAPE_POINTS: usize = 6;
/// MIDI channels, each with its own pitch bend.
pub(super) const MIDI_CHANNELS: usize = 16;
/// The channel whose bend moves every note, as the MPE master channel does.
pub(super) const MASTER_CHANNEL: usize = 0;

/// Length of a synthesis frame, rounded up to a power of two in samples.
pub(super) const FRAME_SECONDS: f64 = 0.02;
pub(super) const MIN_FRAME: usize = 256;
pub(super) const MAX_FRAME: usize = 8_192;
/// Hops in a synthesis frame.
pub(super) const OVERLAP: usize = 4;
/// Samples of noise before it repeats.
pub(super) const NOISE_FRAMES: usize = 65_536;
pub(super) const NOISE_SEED: u32 = 0x5eed_f11a;

/// The sounds a voice can resynthesize, in value order. All but the last are
/// generated from formulas.
pub(super) const SOURCES: [&str; 10] = [
    "Saw", "Square", "Reed", "Choir", "Voice", "Bell", "Glass", "Growl", "Wind", "File",
];
/// How many of them are generated.
pub(super) const GENERATED: usize = SOURCES.len() - 1;
pub(super) const SOURCE_FILE: usize = GENERATED;

pub(super) const SCAN_MODES: [&str; 3] = ["Once", "Loop", "Ping-Pong"];
pub(super) const SCAN_ONCE: usize = 0;
pub(super) const SCAN_PING_PONG: usize = 2;

pub(super) const RIPPLE_MODES: [&str; 2] = ["Phaser", "Comb"];
pub(super) const RIPPLE_COMB: usize = 1;
/// Harmonics one comb cycle spans at a density of 1.
pub(super) const COMB_HARMONICS: f32 = 8.0;

pub(super) const LFO_SHAPES: [&str; 5] = ["Sine", "Triangle", "Saw", "Square", "Random"];
pub(super) const LFO_SINE: usize = 0;
pub(super) const LFO_TRIANGLE: usize = 1;
pub(super) const LFO_SAW: usize = 2;
pub(super) const LFO_SQUARE: usize = 3;

/// Matrix sources, in value order.
pub(super) const MOD_SOURCES: [&str; 7] = [
    "Off", "Env 2", "LFO 1", "LFO 2", "Velocity", "Key", "Random",
];
/// Matrix destinations, in value order.
pub(super) const MOD_DESTINATIONS: [&str; 14] = [
    "Off",
    "Scan Position",
    "Pitch",
    "Formant",
    "Cutoff",
    "Stretch",
    "Noise Balance",
    "Shape Amount",
    "Ripple Depth",
    "Ripple Offset",
    "Detune",
    "Blur",
    "Amp",
    "Pan",
];
pub(super) const DESTINATIONS: usize = MOD_DESTINATIONS.len();
pub(super) const DEST_SCAN: usize = 1;
pub(super) const DEST_PITCH: usize = 2;
pub(super) const DEST_FORMANT: usize = 3;
pub(super) const DEST_CUTOFF: usize = 4;
pub(super) const DEST_STRETCH: usize = 5;
pub(super) const DEST_NOISE: usize = 6;
pub(super) const DEST_SHAPE: usize = 7;
pub(super) const DEST_RIPPLE_DEPTH: usize = 8;
pub(super) const DEST_RIPPLE_OFFSET: usize = 9;
pub(super) const DEST_DETUNE: usize = 10;
pub(super) const DEST_BLUR: usize = 11;
pub(super) const DEST_AMP: usize = 12;
pub(super) const DEST_PAN: usize = 13;
/// What an amount of 1 means at the destinations that are not 0 to 1.
pub(super) const MOD_PITCH_SEMITONES: f64 = 24.0;
pub(super) const MOD_CUTOFF_SEMITONES: f64 = 96.0;
pub(super) const MOD_DETUNE_CENTS: f64 = 100.0;
pub(super) const MOD_BLUR_MS: f64 = 2_000.0;

pub(super) const SEMITONES: f64 = 12.0;
/// Key tracking pivots on this MIDI key.
pub(super) const KEY_PIVOT: f64 = 60.0;
/// Key source: keys this far from the pivot read as -1 and 1.
pub(super) const KEY_SPAN: f64 = 60.0;
/// A stretch of 1 makes each octave of harmonics this much wider.
pub(super) const MAX_STRETCH: f64 = 0.25;
/// Octaves of harmonics the drawn partial filter spans: 1 to 512.
pub(super) const SHAPE_OCTAVES: f32 = 9.0;
/// Steps the drawn filter is tabulated in.
pub(super) const SHAPE_STEPS: usize = 64;
/// Range of the drawn filter, in dB.
pub(super) const SHAPE_DB: (f64, f64) = (-60.0, 12.0);
/// Decibels in a factor of two.
pub(super) const DB_PER_OCTAVE: f64 = 6.020_599_913_279_624;
/// Extra gain of a full resonance, and its half-width in octaves.
pub(super) const RESONANCE_GAIN: f32 = 9.0;
pub(super) const RESONANCE_WIDTH: f32 = 0.12;
/// Most the envelope may lift a partial, as log2 gain (36 dB), and most it
/// may cut it.
pub(super) const FORMANT_LIFT: f32 = 6.0;
pub(super) const FORMANT_CUT: f32 = -20.0;
/// Partials quieter than this are skipped (-120 dB).
pub(super) const SILENT: f32 = 1e-6;
/// Smeared levels below this are zeroed, well above the denormals.
pub(super) const FLUSH: f32 = 1e-12;
/// Highest partial, in cycles per sample.
pub(super) const MAX_STEP: f32 = 0.499;
/// Level a voice keeps under the output's soft limit.
pub(super) const VOICE_GAIN: f32 = 0.9;
/// The output stays linear up to here, then bends towards 1.
pub(super) const LIMIT_KNEE: f64 = 0.7;

/// RMS level the generated sources are set to.
pub(super) const SOURCE_RMS: f32 = 0.16;

/// Most of a file that is analyzed.
pub(super) const MAX_SECONDS: f64 = 30.0;
/// Length of an analysis window, rounded up to a power of two in samples.
pub(super) const ANALYSIS_SECONDS: f64 = 0.06;
pub(super) const MIN_ANALYSIS: usize = 256;
/// Hops in an analysis window.
pub(super) const ANALYSIS_OVERLAP: usize = 8;
/// A peak this far below the file's loudest partial is ignored (-90 dB).
pub(super) const PEAK_FLOOR: f64 = 3.2e-5;
/// Most a partial may move between two analysis frames, as a share of its
/// frequency, and the least it is always allowed, in bins.
pub(super) const TRACK_REACH: f64 = 0.03;
pub(super) const TRACK_BINS: f64 = 1.0;
/// Partials shorter than this many frames count as noise.
pub(super) const MIN_TRACK: usize = 6;
/// Partials whose frequency shakes more than this, in bins per frame per
/// frame, count as noise.
pub(super) const MAX_SHAKE: f64 = 0.35;
/// Bins either side of a partial that belong to it.
pub(super) const PEAK_REACH: usize = 4;
/// Partials below this share of the loudest do not vote on the pitch.
pub(super) const VOTE_FLOOR: f64 = 0.05;
/// How far a partial may sit from a whole multiple of the pitch, as a share,
/// and the highest multiple asked.
pub(super) const VOTE_REACH: f64 = 0.03;
pub(super) const VOTE_HARMONICS: f64 = 10.0;
/// Share of frames that need a pitch before a file counts as pitched.
pub(super) const PITCHED_SHARE: f64 = 0.2;
/// The root of a file without a pitch: middle C.
pub(super) const UNPITCHED_ROOT: f64 = 261.625_565_300_598_6;

/// Picture files that load as a spectrum.
pub const PICTURE_EXTENSIONS: [&str; 1] = ["png"];
/// Longest side of a picture that is read.
pub(super) const MAX_PICTURE: u32 = 4_096;
/// Most moments a picture is reduced to, and how long it lasts.
pub(super) const PICTURE_MOMENTS: usize = 512;
pub(super) const PICTURE_SECONDS: f64 = 4.0;

/// Share of an analysis that has gone by once the spectra are taken, and once
/// the melody is found too. For its progress display.
pub(super) const SPECTRA_DONE: f32 = 0.63;
pub(super) const MELODY_DONE: f32 = 0.95;

/// Memory for analyzed files nothing plays, so a rebuild of the processor is
/// instant. Room for about eight of the largest, or hundreds of short ones.
pub(super) const CACHED_BYTES: usize = 128 * 1024 * 1024;
