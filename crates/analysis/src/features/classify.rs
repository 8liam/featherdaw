//! Rule-based one-shot or loop and sample class guesses.

use crate::config::{
    BASS_MIN_LOW_RATIO, HAT_MAX_DECAY_SECS, KICK_MAX_CENTROID_HZ, KICK_MIN_LOW_RATIO,
    LOOP_BEAT_TOLERANCE, LOOP_MIN_ONSETS, LOOP_MIN_SECS, LOOP_MIN_TAIL_RATIO,
    LOOP_MIN_TEMPO_CONFIDENCE, METAL_MIN_CENTROID_HZ, NOISY_MIN_FLATNESS,
    PERCUSSIVE_MAX_DECAY_SECS, SECS_PER_MINUTE, SNARE_MIN_BODY_RATIO, SNARE_MIN_CENTROID_HZ,
    TONAL_MIN_PEAKINESS, VOCAL_MAX_CENTROID_HZ, VOCAL_MAX_FLATNESS, VOCAL_MIN_CENTROID_HZ,
};
use crate::types::{Playback, SampleClass, SpectralFeatures, TempoEstimate};

/// One-shot or loop.
///
/// A loop is at least 1 s long with 4 or more onsets and a tempo, and either
/// lasts a whole number of beats (within 10 % of a beat) at a confident
/// tempo, or still sounds at its end (tail ratio over 0.2). A long one-shot phrase
/// with a steady pulse can pass as a loop; a loop with a fade-out or an
/// unusual length can read as a one-shot.
pub fn guess_playback(
    duration_secs: f64,
    onset_count: u32,
    tempo: Option<TempoEstimate>,
    features: &SpectralFeatures,
) -> Playback {
    if duration_secs < LOOP_MIN_SECS || onset_count < LOOP_MIN_ONSETS {
        return Playback::OneShot;
    }
    let beat_aligned = tempo.is_some_and(|tempo| {
        let beats = duration_secs * f64::from(tempo.bpm) / f64::from(SECS_PER_MINUTE);
        tempo.confidence >= LOOP_MIN_TEMPO_CONFIDENCE
            && (beats - beats.round()).abs() <= LOOP_BEAT_TOLERANCE
    });
    let sounds_to_end = tempo.is_some() && features.tail_ratio >= LOOP_MIN_TAIL_RATIO;
    if beat_aligned || sounds_to_end {
        Playback::Loop
    } else {
        Playback::OneShot
    }
}

/// Sample class from spectral features and playback.
///
/// Rules, in order: loops are `Loop`; percussive sounds (decay under
/// 0.6 s) split into kick (mostly under 150 Hz), hat or cymbal (noisy and
/// bright, split by decay), snare or clap (noisy, mid centroid, split by
/// 150 to 500 Hz body energy) and perc; sustained sounds split into bass,
/// tonal (peaky chroma), vocal (mid centroid, low flatness) and fx.
/// Accuracy is rough: toms read as kick or perc, rimshots as perc, claps
/// with room tone as snare, and vocal against tonal is often wrong.
pub fn classify(playback: Playback, features: &SpectralFeatures) -> SampleClass {
    if playback == Playback::Loop {
        return SampleClass::Loop;
    }
    if features.decay_secs < PERCUSSIVE_MAX_DECAY_SECS {
        classify_hit(features)
    } else {
        classify_sustained(features)
    }
}

fn classify_hit(features: &SpectralFeatures) -> SampleClass {
    let noisy = features.flatness >= NOISY_MIN_FLATNESS;
    if features.low_band_ratio >= KICK_MIN_LOW_RATIO && features.centroid_hz <= KICK_MAX_CENTROID_HZ
    {
        SampleClass::Kick
    } else if noisy && features.centroid_hz >= METAL_MIN_CENTROID_HZ {
        if features.decay_secs <= HAT_MAX_DECAY_SECS {
            SampleClass::Hat
        } else {
            SampleClass::Cymbal
        }
    } else if noisy && features.centroid_hz >= SNARE_MIN_CENTROID_HZ {
        if features.body_band_ratio >= SNARE_MIN_BODY_RATIO {
            SampleClass::Snare
        } else {
            SampleClass::Clap
        }
    } else {
        SampleClass::Perc
    }
}

fn classify_sustained(features: &SpectralFeatures) -> SampleClass {
    let noisy = features.flatness >= NOISY_MIN_FLATNESS;
    if features.low_band_ratio >= BASS_MIN_LOW_RATIO {
        SampleClass::Bass
    } else if noisy && features.centroid_hz >= METAL_MIN_CENTROID_HZ {
        SampleClass::Cymbal
    } else if features.chroma_peakiness >= TONAL_MIN_PEAKINESS {
        SampleClass::Tonal
    } else if (VOCAL_MIN_CENTROID_HZ..=VOCAL_MAX_CENTROID_HZ).contains(&features.centroid_hz)
        && features.flatness <= VOCAL_MAX_FLATNESS
    {
        SampleClass::Vocal
    } else {
        SampleClass::Fx
    }
}
