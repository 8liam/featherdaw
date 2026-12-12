//! Song analysis knobs. Every window, weight and threshold of the song
//! analyzer lives here.

use super::types::ChordQuality;

// Frames.

/// Short STFT window in seconds (rounded up to a power of two: 1024 at 44.1 kHz).
pub const SHORT_FRAME_SECS: f32 = 0.02;
/// Short STFT hop as a fraction of its window.
pub const SHORT_HOP_FRACTION: usize = 4;
/// Long STFT window in seconds (8192 at 44.1 kHz), for pitch classes and bands.
pub const LONG_FRAME_SECS: f32 = 0.17;
/// Long STFT hop as a fraction of its window.
pub const LONG_HOP_FRACTION: usize = 4;
/// Compression gain for low-band flux. Lower than the mid and high gain so
/// the faint low spill of a noise hit stays far under a kick.
pub const LOW_FLUX_LOG_GAIN: f32 = 10.0;
/// A mid bin counts as rising with a noisy hit when its rise beats this share
/// of the frame's largest rise.
pub const NOISY_RISE_FRACTION: f32 = 0.1;
/// Edges of the six reported bands in Hz.
pub const BAND_EDGES_HZ: [f32; 7] = [20.0, 60.0, 250.0, 500.0, 2_000.0, 6_000.0, 20_000.0];
/// Lowest frequency of the chord chroma, above most kick and bass energy.
pub const CHORD_CHROMA_MIN_HZ: f32 = 130.0;
/// Highest frequency of the chord chroma.
pub const CHORD_CHROMA_MAX_HZ: f32 = 5_000.0;
/// Lowest frequency of the lead-register chroma.
pub const LEAD_CHROMA_MIN_HZ: f32 = 1_000.0;
/// Highest frequency of the lead-register chroma.
pub const LEAD_CHROMA_MAX_HZ: f32 = 5_000.0;

// Beats.

/// Weights of the low, mid and high band flux in the beat envelope.
pub const ENVELOPE_BAND_WEIGHTS: [f32; 3] = [1.0, 1.0, 0.5];
/// Half width of the moving mean removed from the envelope, in seconds.
pub const ENVELOPE_MEAN_SECS: f32 = 0.4;
/// Cost of a beat gap that strays from the period (Ellis's tightness).
pub const BEAT_TIGHTNESS: f32 = 100.0;
/// Shortest beat gap the tracker considers, in periods.
pub const BEAT_MIN_PERIODS: f32 = 0.5;
/// Longest beat gap the tracker considers, in periods.
pub const BEAT_MAX_PERIODS: f32 = 2.0;
/// Tempo assumed when none is found.
pub const DEFAULT_BPM: f32 = 120.0;
/// Envelope level, as a share of its `PEAK_QUANTILE`, that marks audio as active.
pub const BEAT_ACTIVE_FRACTION: f32 = 0.1;
/// Quantile used as a robust maximum (ignores a few outlier frames).
pub const PEAK_QUANTILE: f32 = 0.97;
/// Fewest beats for the least-squares tempo refit.
pub const MIN_FIT_BEATS: usize = 8;
/// Largest change the refit may make to the autocorrelation tempo, as a ratio.
pub const BPM_FIT_MAX_CHANGE: f32 = 0.04;
/// Half width of the window that reads an onset at a beat, in beats.
pub const BEAT_CUE_TOLERANCE: f64 = 0.15;
/// Beats per bar of the grid.
pub const BEATS_PER_BAR: u8 = 4;
/// Downbeat score weight of a chord change on the bar's first beat.
pub const DOWNBEAT_CHROMA_WEIGHT: f32 = 1.0;
/// Downbeat score weight of a low hit on the bar's first beat.
pub const DOWNBEAT_LOW_WEIGHT: f32 = 0.25;
/// Downbeat score weight of noisy hits on back beats against front beats.
pub const DOWNBEAT_SNARE_WEIGHT: f32 = 1.0;

// Bass.

/// Length of the bass FFT in seconds (rounded up to a power of two).
pub const BASS_FFT_SECS: f64 = 0.37;
/// Share of each beat skipped before the bass FFT, so the kick has decayed.
pub const BASS_SKIP_BEATS: f64 = 0.25;
/// Lowest bass note, E1.
pub const BASS_MIN_MIDI: u8 = 28;
/// Highest bass note, E3.
pub const BASS_MAX_MIDI: u8 = 52;
/// Bottom of the range searched for the strongest low peak, in Hz.
pub const BASS_MIN_HZ: f32 = 30.0;
/// Top of the range searched for the strongest low peak, in Hz.
pub const BASS_MAX_HZ: f32 = 250.0;
/// Weights of harmonics 1 to 4 in a note's salience.
pub const BASS_HARMONIC_WEIGHTS: [f32; 4] = [1.0, 0.5, 0.33, 0.25];
/// A note's fundamental must reach this share of the strongest low peak.
pub const BASS_FUNDAMENTAL_SHARE: f32 = 0.3;
/// Beats this far under the loudest bass beat, in dB, read as silent.
pub const BASS_RANGE_DB: f32 = -24.0;
/// Absolute floor of a bass peak in amplitude units (about -60 dBFS).
pub const BASS_MIN_LEVEL: f32 = 1e-3;
/// Off-beat low onset, against the on-beat one, that marks a busy beat.
pub const BASS_BUSY_RATIO: f32 = 0.5;
/// Off-beat low onset, against the song's `PEAK_QUANTILE`, that marks a busy beat.
pub const BASS_BUSY_FLOOR: f32 = 0.2;

// Chords and key.

/// Share of each beat skipped before its chroma, in beats.
pub const CHORD_SKIP_BEATS: f64 = 0.2;
/// Half bars quieter than this share of the loudest carry no chord.
pub const CHORD_MIN_ENERGY_SHARE: f32 = 0.02;
/// Half bars with flatter chroma (peak over mean) carry no chord.
pub const CHORD_MIN_PEAKINESS: f32 = 1.5;
/// Score added when the bass plays the chord's root.
pub const BASS_ROOT_BONUS: f32 = 0.1;
/// Score the Viterbi pass charges for a chord change.
pub const CHORD_CHANGE_PENALTY: f32 = 0.05;
/// Chord templates: quality, intervals above the root, prior weight.
/// Triads lead so harmonics and passing notes do not turn them into 7ths.
pub const CHORD_TEMPLATES: [(ChordQuality, &[u8], f32); 10] = [
    (ChordQuality::Major, &[0, 4, 7], 1.0),
    (ChordQuality::Minor, &[0, 3, 7], 1.0),
    (ChordQuality::Diminished, &[0, 3, 6], 0.9),
    (ChordQuality::Augmented, &[0, 4, 8], 0.85),
    (ChordQuality::Sus2, &[0, 2, 7], 0.9),
    (ChordQuality::Sus4, &[0, 5, 7], 0.9),
    (ChordQuality::Major7, &[0, 4, 7, 11], 0.93),
    (ChordQuality::Minor7, &[0, 3, 7, 10], 0.93),
    (ChordQuality::Dominant7, &[0, 4, 7, 10], 0.93),
    (ChordQuality::Power, &[0, 7], 0.85),
];
/// Relative keys closer than this in profile correlation are settled by chords.
pub const KEY_RELATIVE_MARGIN: f32 = 0.15;
/// Bars per phrase when weighting tonic chords for the key.
pub const KEY_PHRASE_BARS: u32 = 4;
/// Weight of a tonic chord that opens or closes the song.
pub const KEY_EDGE_CHORD_WEIGHT: f32 = 3.0;
/// Weight of a tonic chord on a phrase start.
pub const KEY_PHRASE_WEIGHT: f32 = 2.0;
/// Weight of a tonic chord on another bar start.
pub const KEY_BAR_WEIGHT: f32 = 1.0;
/// Weight of a tonic chord mid-bar.
pub const KEY_OTHER_WEIGHT: f32 = 0.5;
/// Numeral of each interval above a major tonic.
pub const MAJOR_NUMERALS: [&str; 12] = [
    "I", "bII", "II", "bIII", "III", "IV", "#IV", "V", "bVI", "VI", "bVII", "VII",
];
/// Numeral of each interval above a natural minor tonic.
pub const MINOR_NUMERALS: [&str; 12] = [
    "I", "bII", "II", "III", "#III", "IV", "#IV", "V", "VI", "#VI", "VII", "#VII",
];
/// Bars that change chord mid-bar, as a share, above which loops count half bars.
pub const MID_BAR_CHANGE_SHARE: f32 = 0.25;
/// Shortest chord loop.
pub const MIN_LOOP_CHORDS: usize = 2;
/// Longest chord loop.
pub const MAX_LOOP_CHORDS: usize = 8;
/// Fewest repeats for a loop.
pub const MIN_LOOP_REPEATS: usize = 2;

// Drums.

/// Step window start before the step, in sixteenths.
pub const STEP_WINDOW_BEFORE: f64 = 0.3;
/// Step window end after the step, in sixteenths (late, to catch swing).
pub const STEP_WINDOW_AFTER: f64 = 0.45;
/// A step is a hit above this share of the band's reference level.
pub const DRUM_HIT_FRACTION: f32 = 0.35;
/// Summed hit strength in a bar that counts as fully active.
pub const DRUM_FULL_HITS: f32 = 2.0;
/// Summed kick, snare and hat activity that makes a bar a drum bar.
pub const DRUM_BAR_MIN_ACTIVITY: f32 = 1.5;
/// Delay of an off-beat sixteenth, in sixteenths, that reads as swing 1
/// (full triplet feel).
pub const SWING_FULL_DELAY_STEPS: f64 = 1.0 / 3.0;

// Mix.

/// Lowest frequency of the tilt fit in Hz.
pub const TILT_MIN_HZ: f32 = 100.0;
/// Highest frequency of the tilt fit in Hz.
pub const TILT_MAX_HZ: f32 = 10_000.0;
/// Bands per octave in the tilt fit.
pub const TILT_BANDS_PER_OCTAVE: f32 = 3.0;
/// Frames this far under the loudest, in dB, are left out of the centroid.
pub const CENTROID_GATE_DB: f32 = -60.0;
/// Half width of the running minimum that measures sustain, in seconds.
pub const SUSTAIN_WINDOW_SECS: f32 = 0.15;

// Bars and sections.

/// Lead chroma peak over mean that marks a clear pitch.
pub const LEAD_MIN_PEAKINESS: f32 = 3.0;
/// Lead chroma energy, against the chord chroma, below which there is no lead.
pub const LEAD_MIN_SHARE: f32 = 0.05;
/// dB that scale one unit of a band in the bar feature vector.
pub const BAND_FEATURE_SCALE_DB: f32 = 30.0;
/// Weight of unit chroma in the bar feature vector.
pub const CHROMA_FEATURE_WEIGHT: f32 = 0.5;
/// Bars either side compared for novelty.
pub const NOVELTY_WINDOW_BARS: usize = 4;
/// Bars either side a novelty peak must beat.
pub const NOVELTY_PEAK_RADIUS: usize = 2;
/// Lowest novelty that makes a boundary.
pub const NOVELTY_MIN: f32 = 0.5;
/// Novelty that gives a boundary confidence 1.
pub const NOVELTY_FULL: f32 = 1.5;
/// Shortest section in bars.
pub const MIN_SECTION_BARS: usize = 4;
/// Phrase length boundaries snap to, in bars.
pub const PHRASE_BARS: usize = 4;
/// Novelty a snapped boundary keeps, as a share of the peak it moved from.
pub const SNAP_KEEP: f32 = 0.6;
/// Largest feature distance between sections that share a letter.
pub const GROUP_MAX_DISTANCE: f32 = 0.5;
/// Drum activity at which drums count as playing in a section.
pub const DRUMS_PLAYING: f32 = 0.5;
/// An opening section under this share of the top energy is an intro.
pub const INTRO_ENERGY_SHARE: f32 = 0.7;
/// A closing section under this share of the one before is an outro.
pub const OUTRO_ENERGY_DROP: f32 = 0.85;
/// A section with drums at this share of the top energy is a drop.
pub const DROP_ENERGY_SHARE: f32 = 0.85;
/// Second-half over first-half energy that makes a section before a drop a build.
pub const BUILD_RISE: f32 = 1.15;
/// Fewest sections before a one-off middle section reads as a bridge.
pub const BRIDGE_MIN_SECTIONS: usize = 4;

// Report.

/// Confidence under which a warning is added.
pub const LOW_CONFIDENCE: f32 = 0.2;
