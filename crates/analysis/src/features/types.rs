//! Types for the feature functions.

/// Onset strength over time and the onsets picked from it.
#[derive(Debug, Clone, PartialEq)]
pub struct OnsetAnalysis {
    /// Spectral flux per STFT frame.
    pub envelope: Vec<f32>,
    /// Seconds between envelope values.
    pub hop_secs: f32,
    /// Onset times in seconds.
    pub onset_times: Vec<f32>,
}

/// Decay and tail of the RMS envelope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFeatures {
    /// Seconds from the loudest window until the level falls by `DECAY_DROP_DB`,
    /// or until the end when it never does.
    pub decay_secs: f32,
    /// Mean level over the final `TAIL_FRACTION` against the peak, 0 to 1.
    pub tail_ratio: f32,
    /// Seconds from the first window within `SOUND_START_DROP_DB` of the peak to the peak.
    pub peak_secs: f32,
    /// Mean level over the first `EARLY_FRACTION` after the sound starts, against the peak.
    pub early_ratio: f32,
}

/// Window and hop sizes for one STFT pass.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameLayout {
    /// FFT length, a power of two.
    pub size: usize,
    /// Samples between frame starts.
    pub hop: usize,
}

/// Biquad coefficients, normalized so a0 = 1.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Biquad {
    /// Feed-forward b0, b1, b2.
    pub b: [f64; 3],
    /// Feedback a1, a2.
    pub a: [f64; 2],
}

/// Autocorrelation normalized by lag zero, for lags `0..=max_lag`.
pub(crate) struct Autocorrelation(pub Vec<f32>);
