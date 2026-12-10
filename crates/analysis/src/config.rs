//! Analysis thresholds and constants. Every heuristic knob lives here.

/// Bump when any algorithm or threshold changes, so cached results recompute.
pub const ANALYSIS_VERSION: u32 = 1;

/// Folder inside the app cache directory that holds analysis files.
pub const ANALYSIS_CACHE_DIR: &str = "analysis";
/// Extension of a cache entry.
pub const CACHE_FILE_EXTENSION: &str = "json";
/// Extension of a cache entry that is still being written.
pub const CACHE_TEMP_EXTENSION: &str = "tmp";
/// File extensions a folder batch picks up, lower case.
pub const AUDIO_EXTENSIONS: [&str; 9] = [
    "wav", "wave", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf",
];

/// Asks the decoder to keep the file's own sample rate.
pub const NATIVE_SAMPLE_RATE: u32 = 0;
/// Folder names a batch never enters (macOS zip residue). Dot names are skipped too.
pub const SKIPPED_DIR_NAMES: [&str; 1] = ["__MACOSX"];
/// Seconds per minute.
pub const SECS_PER_MINUTE: f32 = 60.0;
/// Pitch classes in an octave.
pub const PITCH_CLASSES: usize = 12;
/// Semitones per octave, as a float.
pub const SEMITONES: f32 = 12.0;

/// Lowest level reported in dB. Silence reads as this instead of minus infinity.
pub const DB_FLOOR: f32 = -120.0;
/// Guards divisions and logarithms against zero.
pub const EPSILON: f32 = 1e-12;

/// Pitch class names, C first.
pub const PITCH_CLASS_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

// Loudness (ITU-R BS.1770-4 K-weighting, coefficients as in libebur128).

/// Stage 1 high shelf centre frequency in Hz.
pub const K_SHELF_HZ: f64 = 1_681.974_450_955_533;
/// Stage 1 high shelf gain in dB.
pub const K_SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
/// Stage 1 high shelf Q.
pub const K_SHELF_Q: f64 = 0.707_175_236_955_419_6;
/// Exponent that derives the shelf's band gain from its high gain.
pub const K_SHELF_BAND_EXPONENT: f64 = 0.499_666_774_154_541_6;
/// Stage 2 high-pass corner in Hz.
pub const K_HIGHPASS_HZ: f64 = 38.135_470_876_024_44;
/// Stage 2 high-pass Q.
pub const K_HIGHPASS_Q: f64 = 0.500_327_037_323_877_3;
/// Offset in the BS.1770 loudness formula.
pub const LUFS_OFFSET: f64 = -0.691;
/// Gating block length in seconds.
pub const LUFS_BLOCK_SECS: f64 = 0.4;
/// Gating block step in seconds (75 % overlap).
pub const LUFS_STEP_SECS: f64 = 0.1;
/// Absolute gate in LUFS.
pub const LUFS_ABSOLUTE_GATE: f64 = -70.0;
/// Relative gate below the absolutely gated loudness, in LU.
pub const LUFS_RELATIVE_GATE: f64 = -10.0;

// Spectrum.

/// Target STFT window for onsets and spectral features, in seconds (rounded up to a power of two).
pub const ONSET_FRAME_SECS: f32 = 0.046;
/// STFT hop for onsets and spectral features, as a fraction of the window.
pub const ONSET_HOP_FRACTION: usize = 4;
/// Target STFT window for the chromagram, in seconds. Long, for low-note resolution.
pub const CHROMA_FRAME_SECS: f32 = 0.186;
/// Chroma hop as a fraction of the window.
pub const CHROMA_HOP_FRACTION: usize = 4;
/// Lowest frequency folded into the chromagram, in Hz.
pub const CHROMA_MIN_HZ: f32 = 55.0;
/// Highest frequency folded into the chromagram, in Hz.
pub const CHROMA_MAX_HZ: f32 = 4200.0;
/// Reference pitch: A4 in Hz.
pub const A4_HZ: f32 = 440.0;
/// MIDI note number of A4.
pub const A4_MIDI: f32 = 69.0;
/// Fraction of energy that defines the rolloff frequency.
pub const ROLLOFF_FRACTION: f32 = 0.85;
/// Upper edge of the low band in Hz.
pub const LOW_BAND_HZ: f32 = 150.0;
/// Upper edge of the body band (snare shell, low mids) in Hz.
pub const BODY_BAND_HZ: f32 = 500.0;
/// Lower edge of the high band in Hz.
pub const HIGH_BAND_HZ: f32 = 5000.0;

// Envelope.

/// RMS envelope window in seconds.
pub const ENVELOPE_WINDOW_SECS: f32 = 0.01;
/// Drop from the peak that ends the decay, in dB.
pub const DECAY_DROP_DB: f32 = 30.0;
/// Final share of the envelope used for the tail ratio.
pub const TAIL_FRACTION: f32 = 0.1;

// Onsets (spectral flux on log-compressed magnitudes).

/// Compression gain inside `ln(1 + gain * magnitude)`.
pub const FLUX_LOG_GAIN: f32 = 1000.0;
/// Magnitude (amplitude units) subtracted before compression, so window
/// sidelobes of steady tones do not flicker into onsets. About -80 dBFS.
pub const FLUX_MAGNITUDE_FLOOR: f32 = 1e-4;
/// Frames either side a peak must beat to count as an onset.
pub const ONSET_PEAK_RADIUS: usize = 3;
/// Frames either side used for the moving-mean threshold.
pub const ONSET_MEAN_RADIUS: usize = 12;
/// Margin above the moving mean, as a fraction of the largest flux value.
pub const ONSET_DELTA: f32 = 0.07;
/// Shortest gap between two onsets in seconds.
pub const ONSET_MIN_GAP_SECS: f32 = 0.05;

// Tempo (autocorrelation of the onset envelope).

/// Lowest tempo reported.
pub const MIN_BPM: f32 = 60.0;
/// Highest tempo reported.
pub const MAX_BPM: f32 = 200.0;
/// Candidate grid step in BPM.
pub const BPM_STEP: f32 = 0.05;
/// Centre of the log-normal tempo prior that breaks octave ties.
pub const BPM_PRIOR_CENTER: f32 = 120.0;
/// Width of the tempo prior in octaves.
pub const BPM_PRIOR_OCTAVES: f32 = 1.0;
/// Half width in frames of the triangle that smooths the onset envelope before autocorrelation.
pub const TEMPO_SMOOTH_RADIUS: usize = 2;
/// The chosen period is refined on the autocorrelation peak at this many periods,
/// which divides lag rounding error by the same factor.
pub const TEMPO_REFINE_PERIODS: usize = 4;
/// Lags either side of the expected refinement peak searched for the true maximum.
pub const TEMPO_REFINE_SEARCH: usize = 2;
/// Weight of the double-period autocorrelation in a candidate's score.
pub const BPM_SECOND_PERIOD_WEIGHT: f32 = 0.5;
/// Shortest audio that gets a tempo, in seconds.
pub const TEMPO_MIN_SECS: f64 = 2.0;
/// Fewest onsets for a tempo.
pub const TEMPO_MIN_ONSETS: u32 = 4;
/// Lowest confidence that still reports a tempo.
pub const TEMPO_MIN_CONFIDENCE: f32 = 0.1;

// Key (Krumhansl-Kessler probe-tone profiles).

/// Major profile, C first.
pub const KRUMHANSL_MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
/// Minor profile, C first.
pub const KRUMHANSL_MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];
/// Semitones from a major tonic up to its relative minor.
pub const RELATIVE_MINOR_SHIFT: u8 = 9;
/// Semitones from a minor tonic up to its relative major.
pub const RELATIVE_MAJOR_SHIFT: u8 = 3;
/// Chroma peak-to-mean ratio below which audio counts as unpitched (no key).
pub const KEY_MIN_PEAKINESS: f32 = 1.6;

// Playback.

/// Audio shorter than this is always a one-shot, in seconds.
pub const LOOP_MIN_SECS: f64 = 1.0;
/// Fewest onsets for a loop.
pub const LOOP_MIN_ONSETS: u32 = 4;
/// Tempo confidence that makes a beat-aligned length count as a loop.
pub const LOOP_MIN_TEMPO_CONFIDENCE: f32 = 0.3;
/// Allowed distance from a whole beat count, as a fraction of a beat.
pub const LOOP_BEAT_TOLERANCE: f64 = 0.1;
/// Tail ratio above which rhythmic audio still sounds at its end (a loop).
pub const LOOP_MIN_TAIL_RATIO: f32 = 0.2;

// Class (simple rules; see `features::classify`).

/// Decay shorter than this counts as percussive, in seconds.
pub const PERCUSSIVE_MAX_DECAY_SECS: f32 = 0.6;
/// Low-band share that marks a kick.
pub const KICK_MIN_LOW_RATIO: f32 = 0.5;
/// Centroid ceiling for a kick in Hz.
pub const KICK_MAX_CENTROID_HZ: f32 = 600.0;
/// Flatness above which a sound is noise-like.
pub const NOISY_MIN_FLATNESS: f32 = 0.3;
/// Centroid floor for hats and cymbals in Hz.
pub const METAL_MIN_CENTROID_HZ: f32 = 4000.0;
/// Decay ceiling for a hat; longer metal is a cymbal, in seconds.
pub const HAT_MAX_DECAY_SECS: f32 = 0.25;
/// Centroid floor for snares and claps in Hz.
pub const SNARE_MIN_CENTROID_HZ: f32 = 800.0;
/// Body-band share above which a noisy hit is a snare rather than a clap.
pub const SNARE_MIN_BODY_RATIO: f32 = 0.12;
/// Low-band share that marks a sustained sound as bass.
pub const BASS_MIN_LOW_RATIO: f32 = 0.6;
/// Chroma peakiness above which a sustained sound is tonal.
pub const TONAL_MIN_PEAKINESS: f32 = 3.0;
/// Lowest centroid for a voice in Hz.
pub const VOCAL_MIN_CENTROID_HZ: f32 = 300.0;
/// Highest centroid for a voice in Hz.
pub const VOCAL_MAX_CENTROID_HZ: f32 = 3000.0;
/// Highest flatness for a voice.
pub const VOCAL_MAX_FLATNESS: f32 = 0.2;
