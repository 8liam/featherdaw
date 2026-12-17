//! Rule-based one-shot or loop and sample class guesses.

use crate::config::{
    BASS_MIN_LOW_RATIO, BASS808_MIN_DECAY_SECS, EPSILON, FX_MIN_ONSETS, HAT_MAX_DECAY_SECS,
    HAT_MAX_LOW_BODY_RATIO, HAT_MIN_HIGH_RATIO, HIT_MAX_PEAK_SECS, KICK_MAX_CENTROID_HZ,
    KICK_MIN_LOW_RATIO, LOOP_BEAT_TOLERANCE, LOOP_MIN_ONSETS, LOOP_MIN_SECS, LOOP_MIN_TAIL_RATIO,
    LOOP_MIN_TEMPO_CONFIDENCE, LOW_PITCH_MAX_HZ, LOW_PITCH_MIN_CONFIDENCE, METAL_MIN_CENTROID_HZ,
    NOISY_MIN_FLATNESS, PERCUSSIVE_MAX_DECAY_SECS, RIM_MAX_DECAY_SECS, RIM_MIN_CENTROID_HZ,
    RISER_MAX_EARLY_RATIO, RISER_MIN_PEAK_SECS, RISER_MIN_PEAK_SHARE, SECS_PER_MINUTE,
    SNARE_MIN_BODY_RATIO, SNARE_MIN_CENTROID_HZ, TONAL_MIN_PEAKINESS, VOCAL_MAX_CENTROID_HZ,
    VOCAL_MAX_FLATNESS, VOCAL_MIN_CENTROID_HZ,
};
use crate::types::{Playback, RootPitch, SampleClass, SpectralFeatures, TempoEstimate};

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

/// Sample class from spectral features, playback, onsets and root pitch.
///
/// Rules, in order: a sound that starts quiet (first quarter under 20 % of
/// the peak) and peaks late (at least 0.4 s in and past 60 % of its length)
/// is a `Riser`, even when it reads as a loop. Loops are `Loop`. A low
/// pitched one-shot (root under 130 Hz with most energy under 150 Hz) is a
/// kick when it dies within 0.4 s, an 808 when it is a hit that rings on,
/// and bass otherwise. An unpitched one-shot (no root pitch, flat chroma)
/// with 3 or more onsets is `Fx` (scratches, stutters). Percussive sounds (decay under 0.6 s) split into kick (mostly
/// under 150 Hz), hat or open hat (noisy, half its energy over 5 kHz and
/// nearly nothing under 500 Hz, split by decay), snare
/// or clap (noisy, mid centroid, split by 150 to 500 Hz body energy), rim
/// (short and bright), tonal (plucks and stabs: peaky chroma or a steady
/// pitch) and perc. Sustained sounds split into bass
/// (low and pitched), cymbal (noisy and bright), fx (other noise),
/// tonal (peaky chroma or a steady pitch), vocal (mid centroid, low
/// flatness) and fx.
///
/// Audio alone is rough: claps with room tone read as snare, toms as perc,
/// and vocal against tonal is often wrong. File and folder names, when they
/// name a class, override this in `analyze_file`.
pub fn classify(
    playback: Playback,
    features: &SpectralFeatures,
    onset_count: u32,
    duration_secs: f64,
    root: Option<&RootPitch>,
) -> SampleClass {
    let peak_share = f64::from(features.peak_secs) / duration_secs.max(f64::from(EPSILON));
    if features.peak_secs >= RISER_MIN_PEAK_SECS
        && peak_share >= RISER_MIN_PEAK_SHARE
        && features.early_ratio <= RISER_MAX_EARLY_RATIO
    {
        return SampleClass::Riser;
    }
    if playback == Playback::Loop {
        return SampleClass::Loop;
    }
    if let Some(class) = classify_low_pitched(features, root) {
        return class;
    }
    let unpitched = root.is_none() && features.chroma_peakiness < TONAL_MIN_PEAKINESS;
    if unpitched && onset_count >= FX_MIN_ONSETS {
        return SampleClass::Fx;
    }
    if features.decay_secs < PERCUSSIVE_MAX_DECAY_SECS {
        classify_hit(features, root)
    } else {
        classify_sustained(features, root)
    }
}

fn classify_low_pitched(
    features: &SpectralFeatures,
    root: Option<&RootPitch>,
) -> Option<SampleClass> {
    let root = root.filter(|root| root.hz <= LOW_PITCH_MAX_HZ)?;
    if features.low_band_ratio < KICK_MIN_LOW_RATIO || root.confidence < LOW_PITCH_MIN_CONFIDENCE {
        return None;
    }
    let hit = features.peak_secs <= HIT_MAX_PEAK_SECS;
    Some(if hit && features.decay_secs < BASS808_MIN_DECAY_SECS {
        SampleClass::Kick
    } else if hit {
        SampleClass::Bass808
    } else {
        SampleClass::Bass
    })
}

fn classify_hit(features: &SpectralFeatures, root: Option<&RootPitch>) -> SampleClass {
    let noisy = features.flatness >= NOISY_MIN_FLATNESS;
    if features.low_band_ratio >= KICK_MIN_LOW_RATIO && features.centroid_hz <= KICK_MAX_CENTROID_HZ
    {
        SampleClass::Kick
    } else if noisy
        && features.centroid_hz >= METAL_MIN_CENTROID_HZ
        && features.low_band_ratio + features.body_band_ratio < HAT_MAX_LOW_BODY_RATIO
        && features.high_band_ratio >= HAT_MIN_HIGH_RATIO
    {
        if features.decay_secs <= HAT_MAX_DECAY_SECS {
            SampleClass::Hat
        } else {
            SampleClass::OpenHat
        }
    } else if noisy && features.centroid_hz >= SNARE_MIN_CENTROID_HZ {
        if features.body_band_ratio >= SNARE_MIN_BODY_RATIO {
            SampleClass::Snare
        } else {
            SampleClass::Clap
        }
    } else if features.decay_secs <= RIM_MAX_DECAY_SECS
        && features.centroid_hz >= RIM_MIN_CENTROID_HZ
    {
        SampleClass::Rim
    } else if features.chroma_peakiness >= TONAL_MIN_PEAKINESS
        || root.is_some_and(|root| root.confidence >= LOW_PITCH_MIN_CONFIDENCE)
    {
        SampleClass::Tonal
    } else {
        SampleClass::Perc
    }
}

fn classify_sustained(features: &SpectralFeatures, root: Option<&RootPitch>) -> SampleClass {
    let noisy = features.flatness >= NOISY_MIN_FLATNESS;
    let pitched = root.is_some_and(|root| root.confidence >= LOW_PITCH_MIN_CONFIDENCE);
    if features.low_band_ratio >= BASS_MIN_LOW_RATIO && pitched {
        SampleClass::Bass
    } else if noisy && features.centroid_hz >= METAL_MIN_CENTROID_HZ {
        SampleClass::Cymbal
    } else if noisy {
        SampleClass::Fx
    } else if features.chroma_peakiness >= TONAL_MIN_PEAKINESS || pitched {
        SampleClass::Tonal
    } else if (VOCAL_MIN_CENTROID_HZ..=VOCAL_MAX_CENTROID_HZ).contains(&features.centroid_hz)
        && features.flatness <= VOCAL_MAX_FLATNESS
    {
        SampleClass::Vocal
    } else {
        SampleClass::Fx
    }
}
