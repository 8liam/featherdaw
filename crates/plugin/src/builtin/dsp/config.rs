//! DSP constants.

/// Pi as `f64`.
pub(in crate::builtin) const PI: f64 = std::f64::consts::PI;
/// Butterworth Q for a 2-pole filter.
pub(in crate::builtin) const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Highest filter frequency as a share of the sample rate.
pub(in crate::builtin) const MAX_FREQ_RATIO: f64 = 0.49;
/// Lowest filter frequency in Hz.
pub(super) const MIN_FREQ: f64 = 5.0;
/// Magnitudes below this are flushed to zero in feedback paths.
pub(super) const DENORMAL_FLOOR: f32 = 1.0e-20;
/// Level below which a linear value reads as silence.
pub(super) const SILENCE: f32 = 1.0e-9;
/// Decibels per decade of amplitude.
pub(super) const DB_PER_DECADE: f32 = 20.0;
/// Milliseconds in a second.
pub(in crate::builtin) const MS_PER_SECOND: f64 = 1_000.0;
/// Cutoff of the DC blocker in Hz.
pub(super) const DC_CUTOFF: f64 = 10.0;
/// Ramp time of smoothed gain, mix and cutoff parameters.
pub(in crate::builtin) const PARAM_SMOOTHING_SECONDS: f64 = 0.010;
/// Frames between coefficient updates while a filter parameter ramps.
pub(in crate::builtin) const SMOOTHING_BLOCK: usize = 16;
/// Samples the spectrum tap keeps (a power of two).
pub(super) const SPECTRUM_HISTORY: usize = 4_096;
/// FFT length of the spectrum display.
pub(super) const SPECTRUM_FFT: usize = 2_048;
/// Points of the spectrum display, log spaced.
pub(super) const SPECTRUM_POINTS: usize = 96;
/// Frequency range of the spectrum display.
pub(in crate::builtin) const SPECTRUM_MIN_HZ: f64 = 20.0;
pub(in crate::builtin) const SPECTRUM_MAX_HZ: f64 = 20_000.0;
/// Level at the bottom of the spectrum display; the top is 0 dBFS.
pub(super) const SPECTRUM_FLOOR_DB: f32 = -90.0;

/// Lowest pitch the pitch detector looks for, in Hz. Sets its window.
pub(in crate::builtin) const PITCH_MIN_FREQ: f64 = 55.0;
/// Shortest window of the pitch detector, in frames.
pub(super) const PITCH_MIN_WINDOW: usize = 128;
/// Highest pitch the pitch detector looks for, in Hz.
pub(in crate::builtin) const PITCH_MAX_FREQ: f64 = 2_000.0;
/// Normalised difference below which a lag counts as the period (YIN).
pub(super) const PITCH_THRESHOLD: f64 = 0.15;
/// Deepest normalised difference that still counts as pitched when nothing
/// passes `PITCH_THRESHOLD`.
pub(super) const PITCH_UNVOICED: f64 = 0.35;
/// RMS below which the detector reports no pitch (about -60 dBFS).
pub(super) const PITCH_SILENCE_RMS: f64 = 1.0e-3;
/// Semitones in an octave.
pub(in crate::builtin) const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Cents in a semitone.
pub(in crate::builtin) const CENTS_PER_SEMITONE: f64 = 100.0;
/// MIDI key of A4, the tuning reference note.
pub(in crate::builtin) const REFERENCE_KEY: f64 = 69.0;
/// Note names from C, for key choices and tuner readouts.
pub(in crate::builtin) const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Length of a formant-warp transform frame, in seconds, before rounding up
/// to a power of two.
pub(in crate::builtin) const FORMANT_FRAME_SECONDS: f64 = 0.04;
/// Frames of the formant warp that overlap at each point.
pub(super) const FORMANT_OVERLAP: usize = 4;
/// Highest quefrency kept as envelope, in seconds. Below the pitch period
/// of voices and most instruments.
pub(super) const FORMANT_LIFTER_SECONDS: f64 = 0.0015;
/// Smoothing passes of the formant envelope estimate. Each lifts it
/// further onto the harmonic peaks.
pub(super) const FORMANT_ENVELOPE_PASSES: usize = 8;
/// Added to magnitudes before the log, so silent bins stay finite.
pub(super) const FORMANT_LOG_FLOOR: f32 = 1.0e-9;
/// Most a warp may boost or cut one bin, as a natural log (about 24 dB).
pub(super) const FORMANT_MAX_LOG_GAIN: f32 = 2.76;
/// Pitch range an adaptive formant warp looks for, in Hz.
pub(super) const FORMANT_MAX_PITCH_HZ: f64 = 1_000.0;
pub(super) const FORMANT_MIN_PITCH_HZ: f64 = 50.0;
/// Cepstral peak, in nepers, above which a frame counts as pitched. Noise
/// stays near 0.05 at a 2048-frame transform; a clear voice reaches far
/// over 0.1.
pub(super) const FORMANT_VOICED_CEPSTRUM: f32 = 0.1;
/// Share of the pitch period an adaptive lifter keeps: 3 ms at 100 Hz.
pub(super) const FORMANT_ADAPTIVE_FRACTION: f32 = 0.3;
/// Longest adaptive lifter, in seconds.
pub(super) const FORMANT_ADAPTIVE_MAX_SECONDS: f64 = 0.004;
/// Frequency below which a formant-warp tilt bends the warp, in Hz.
pub(in crate::builtin) const FORMANT_TILT_PIVOT_HZ: f64 = 1_000.0;
/// Warps this close to one pass the spectrum untouched.
pub(super) const FORMANT_UNITY: f64 = 1.0e-6;
