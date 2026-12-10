//! Chromagram and key estimate.

use super::spectrum::{FrameLayout, for_each_frame};
use crate::config::{
    A4_HZ, A4_MIDI, CHROMA_FRAME_SECS, CHROMA_HOP_FRACTION, CHROMA_MAX_HZ, CHROMA_MIN_HZ, EPSILON,
    KEY_MIN_PEAKINESS, KRUMHANSL_MAJOR, KRUMHANSL_MINOR,
};
use crate::error::AnalysisError;
use crate::types::{KeyEstimate, Mode, PitchClass};

/// Pitch classes in an octave.
const PITCH_CLASSES: usize = 12;
/// Semitones per octave, as a float.
const SEMITONES: f32 = 12.0;

/// Magnitude summed per pitch class over the whole signal, C first.
///
/// Each STFT bin between 55 Hz and 4.2 kHz adds its magnitude to the pitch
/// class nearest its centre frequency (about 186 ms window). Low notes
/// smear across neighbouring classes because bins there are wider than a
/// semitone; harmonics add energy to the fifth and major third.
pub fn chromagram(samples: &[f32], sample_rate: u32) -> Result<[f32; 12], AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, CHROMA_FRAME_SECS, CHROMA_HOP_FRACTION);
    let classes: Vec<Option<usize>> = (0..=layout.size / 2)
        .map(|bin| pitch_class_of(layout.bin_hz(bin, sample_rate)))
        .collect();
    let mut chroma = [0.0_f32; PITCH_CLASSES];
    for_each_frame(samples, layout, |magnitudes| {
        for (magnitude, class) in magnitudes.iter().zip(&classes) {
            if let Some(class) = class {
                chroma[*class] += magnitude;
            }
        }
    })?;
    Ok(chroma)
}

/// Key from a chromagram by correlation with Krumhansl-Kessler profiles.
///
/// Method: Pearson correlation of the chromagram with all 24 rotated major
/// and minor profiles; the best wins and its correlation is the confidence.
/// Relative keys (C major and A minor) share notes and often swap, and modal
/// or atonal material has no right answer. `None` for silence or when the
/// strongest class is under `KEY_MIN_PEAKINESS` times the mean (unpitched).
pub fn estimate_key(chroma: &[f32; 12]) -> Option<KeyEstimate> {
    if chroma_peakiness(chroma) < KEY_MIN_PEAKINESS {
        return None;
    }
    let mut best: Option<KeyEstimate> = None;
    for (mode, profile) in [
        (Mode::Major, &KRUMHANSL_MAJOR),
        (Mode::Minor, &KRUMHANSL_MINOR),
    ] {
        for tonic in 0..PITCH_CLASSES {
            let rotated: [f32; PITCH_CLASSES] = std::array::from_fn(|class| {
                profile[(class + PITCH_CLASSES - tonic) % PITCH_CLASSES]
            });
            let score = pearson(chroma, &rotated);
            if best.is_none_or(|current| score > current.confidence) {
                best = Some(KeyEstimate {
                    tonic: PitchClass(tonic as u8),
                    mode,
                    confidence: score,
                });
            }
        }
    }
    best.map(|key| KeyEstimate {
        confidence: key.confidence.clamp(0.0, 1.0),
        ..key
    })
}

/// Strongest class over the mean; 1 for flat or silent chroma.
pub(crate) fn chroma_peakiness(chroma: &[f32; 12]) -> f32 {
    let mean = chroma.iter().sum::<f32>() / PITCH_CLASSES as f32;
    if mean <= EPSILON {
        return 1.0;
    }
    chroma.iter().copied().fold(0.0, f32::max) / mean
}

fn pitch_class_of(hz: f32) -> Option<usize> {
    if !(CHROMA_MIN_HZ..=CHROMA_MAX_HZ).contains(&hz) {
        return None;
    }
    let midi = A4_MIDI + SEMITONES * (hz / A4_HZ).log2();
    Some((midi.round() as i64).rem_euclid(PITCH_CLASSES as i64) as usize)
}

/// Zero when either side has no variance.
fn pearson(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let mean_a = a.iter().sum::<f32>() / PITCH_CLASSES as f32;
    let mean_b = b.iter().sum::<f32>() / PITCH_CLASSES as f32;
    let (mut covariance, mut var_a, mut var_b) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        covariance += (x - mean_a) * (y - mean_b);
        var_a += (x - mean_a).powi(2);
        var_b += (y - mean_b).powi(2);
    }
    let denominator = (var_a * var_b).sqrt();
    if denominator <= EPSILON {
        return 0.0;
    }
    covariance / denominator
}
